import { readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';

const tokenFile = process.env.E2E_TOKEN_FILE ?? join(tmpdir(), 'choai-e2e-token');

const token = readFileSync(tokenFile, 'utf8').trim();

async function connect(page: Page): Promise<void> {
	await page.goto('/setup');
	await page.locator('#token').fill(token);
	await page.getByRole('button', { name: '接続' }).click();
	await expect(page).toHaveURL('/');
}

/** 共有 DB を後続テスト（ダッシュボードの整合性チェック）へ汚さないよう削除する。 */
async function cleanupSecurities(page: Page): Promise<void> {
	const headers = { Authorization: `Bearer ${token}` };
	async function removeAll(listPath: string, idOf: (item: unknown) => number): Promise<void> {
		const response = await page.request.get(`/v1/securities/${listPath}`, { headers });
		for (const item of (await response.json()) as unknown[]) {
			await page.request.delete(`/v1/securities/${listPath}/${idOf(item)}`, { headers });
		}
	}
	await removeAll('transactions', (item) => (item as { id: number }).id);
	await removeAll('income', (item) => (item as { id: number }).id);
	await removeAll('rsu-vests', (item) => (item as { id: number }).id);
	await removeAll('loss-carryovers', (item) => (item as { year: number }).year);
	await removeAll('foreign-tax-carryovers', (item) => (item as { year: number }).year);
	await removeAll('accounts', (item) => (item as { id: number }).id);
	await removeAll('instruments', (item) => (item as { id: number }).id);
}

test('証券台帳で口座・銘柄・取引・収益・RSU・繰越を登録・削除しエラーを表示する', async ({
	page
}) => {
	await connect(page);
	await page.goto('/securities');
	await expect(page.getByRole('heading', { name: '証券台帳' })).toBeVisible();
	await expect(page.getByRole('tab', { name: '口座' })).toHaveAttribute('aria-selected', 'true');

	// 口座: 空欄はフォーム内エラー
	await page.getByRole('button', { name: '口座を作成' }).click();
	let dialog = page.getByRole('dialog');
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog.getByRole('alert')).toContainText('口座名を入力してください');
	await dialog.locator('#securities-account-name').fill('特定口座（SBI）');
	await dialog.locator('#securities-account-broker').fill('SBI証券');
	await dialog.locator('#securities-account-kind').click();
	await page.getByRole('option', { name: '特定（源泉徴収あり）' }).click();
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: '特定口座（SBI）' })).toBeVisible();
	await expect(page.getByRole('cell', { name: '特定（源泉徴収あり）' })).toBeVisible();

	// 銘柄: タブ切替は ?tab= に同期する
	await page.getByRole('tab', { name: '銘柄' }).click();
	await expect(page).toHaveURL('/securities?tab=instruments');
	await page.getByRole('button', { name: '銘柄を作成' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#securities-instrument-symbol').fill('VT');
	await dialog.locator('#securities-instrument-name').fill('バンガード・トータル・ワールド');
	await dialog.locator('#securities-instrument-currency').click();
	await page.getByRole('option', { name: 'USD' }).click();
	await dialog.locator('#securities-instrument-kind').click();
	await page.getByRole('option', { name: '外国上場株式等' }).click();
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: 'VT' })).toBeVisible();
	await expect(page.getByRole('cell', { name: 'USD' })).toBeVisible();

	// 取引（USD）: 約定日が欠けるとフォーム内エラー、FX スナップショットで作成
	await page.getByRole('tab', { name: '取引' }).click();
	await page.getByRole('button', { name: '取引を作成' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#securities-transaction-account').click();
	await page.getByRole('option', { name: '特定口座（SBI）' }).click();
	await dialog.locator('#securities-transaction-instrument').click();
	await page.getByRole('option', { name: 'VT バンガード・トータル・ワールド（USD）' }).click();
	await dialog.locator('#securities-transaction-trade-date').fill('2025-06-02');
	await dialog.locator('#securities-transaction-quantity').fill('10');
	await dialog.locator('#securities-transaction-gross').fill('120500');
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog.getByRole('alert')).toContainText('約定日を入力してください');
	await dialog.locator('#securities-transaction-contract-date').fill('2025-06-02');
	await dialog.locator('#securities-transaction-fx-rate-date').fill('2025-06-02');
	await dialog.locator('#securities-transaction-fx-source').fill('mufg-tts');
	await dialog.locator('#securities-transaction-fx-numerator').fill('15785');
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog).toBeHidden();
	const transactionRow = page.getByRole('row', { name: /VT バンガード・トータル・ワールド/ });
	await expect(transactionRow).toContainText('1,205.00 USD');
	await expect(transactionRow).toContainText('190,209 円');

	// 収益（USD）
	await page.getByRole('tab', { name: '収益' }).click();
	await page.getByRole('button', { name: '収益を作成' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#securities-income-account').click();
	await page.getByRole('option', { name: '特定口座（SBI）' }).click();
	await dialog.locator('#securities-income-instrument').click();
	await page.getByRole('option', { name: 'VT バンガード・トータル・ワールド（USD）' }).click();
	await dialog.locator('#securities-income-paid-on').fill('2025-03-15');
	await dialog.locator('#securities-income-gross').fill('2500');
	await dialog.locator('#securities-income-foreign-tax').fill('375');
	await dialog.locator('#securities-income-fx-rate-date').fill('2025-03-15');
	await dialog.locator('#securities-income-fx-source').fill('mufg-ttm');
	await dialog.locator('#securities-income-fx-numerator').fill('14950');
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog).toBeHidden();
	const incomeRow = page.getByRole('row', { name: /VT バンガード・トータル・ワールド/ });
	await expect(incomeRow).toContainText('25.00 USD');
	await expect(incomeRow).toContainText('3.75 USD');

	// RSU（USD）: 給与算入額用と取得費用用の FX を別々に入力する
	await page.getByRole('tab', { name: 'RSU' }).click();
	await page.getByRole('button', { name: 'RSU を作成' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#securities-rsu-account').click();
	await page.getByRole('option', { name: '特定口座（SBI）' }).click();
	await dialog.locator('#securities-rsu-instrument').click();
	await page.getByRole('option', { name: 'VT バンガード・トータル・ワールド（USD）' }).click();
	await dialog.locator('#securities-rsu-vested-on').fill('2025-05-01');
	await dialog.locator('#securities-rsu-shares').fill('10');
	await dialog.locator('#securities-rsu-fair-value').fill('25000');
	await dialog.locator('#securities-rsu-gross').fill('250000');
	await dialog.locator('#securities-rsu-fx-rate-date').fill('2025-05-01');
	await dialog.locator('#securities-rsu-fx-source').fill('mufg-ttm');
	await dialog.locator('#securities-rsu-fx-numerator').fill('14500');
	await dialog.locator('#securities-rsu-cost-fx-rate-date').fill('2025-05-01');
	await dialog.locator('#securities-rsu-cost-fx-source').fill('mufg-tts');
	await dialog.locator('#securities-rsu-cost-fx-numerator').fill('14520');
	await dialog.getByRole('button', { name: '作成' }).click();
	await expect(dialog).toBeHidden();
	const rsuRow = page.getByRole('row', { name: /VT バンガード・トータル・ワールド/ });
	await expect(rsuRow).toContainText('2,500.00 USD');
	await expect(rsuRow).toContainText('362,500 円');
	await expect(rsuRow).toContainText('363,000 円');

	// 繰越: 登録・同じ年の更新・削除
	await page.getByRole('tab', { name: '繰越' }).click();
	const lossForm = page.locator('form:has(#securities-loss-year)');
	await page.locator('#securities-loss-year').fill('2023');
	await page.locator('#securities-loss-amount').fill('100000');
	await lossForm.getByRole('button', { name: '登録・更新' }).click();
	await expect(page.getByRole('cell', { name: '100,000 円' })).toBeVisible();
	await page.locator('#securities-loss-year').fill('2023');
	await page.locator('#securities-loss-amount').fill('150000');
	await lossForm.getByRole('button', { name: '登録・更新' }).click();
	await expect(page.getByRole('cell', { name: '150,000 円' })).toBeVisible();

	const foreignForm = page.locator('form:has(#securities-foreign-year)');
	await page.locator('#securities-foreign-year').fill('2024');
	await page.locator('#securities-foreign-excess').fill('50000');
	await page.locator('#securities-foreign-income-margin').fill('10000');
	await page.locator('#securities-foreign-prefectural-margin').fill('3000');
	await page.locator('#securities-foreign-municipal-margin').fill('3000');
	await foreignForm.getByRole('button', { name: '登録・更新' }).click();
	const foreignRow = page.getByRole('row', { name: /2024 年分/ });
	await expect(foreignRow).toContainText('50,000 円');
	await expect(foreignRow).toContainText('10,000 円');

	await page
		.getByRole('row', { name: /2023 年分/ })
		.getByRole('button', { name: '削除' })
		.click();
	let alertDialog = page.getByRole('alertdialog');
	await alertDialog.getByRole('button', { name: '削除する' }).click();
	await expect(page.getByRole('cell', { name: '2023 年分' })).toHaveCount(0);

	// RSU を削除する
	await page.getByRole('tab', { name: 'RSU' }).click();
	await page
		.getByRole('row', { name: /2,500.00 USD/ })
		.getByRole('button', { name: '削除' })
		.click();
	alertDialog = page.getByRole('alertdialog');
	await alertDialog.getByRole('button', { name: '削除する' }).click();
	await expect(page.getByRole('cell', { name: '2,500.00 USD' })).toHaveCount(0);

	// 使用中の口座は削除できず、サーバーのメッセージを表示する
	await page.getByRole('tab', { name: '口座' }).click();
	await page
		.getByRole('row', { name: /特定口座（SBI）/ })
		.getByRole('button', { name: '削除' })
		.click();
	alertDialog = page.getByRole('alertdialog');
	await alertDialog.getByRole('button', { name: '削除する' }).click();
	await expect(alertDialog.getByRole('alert')).toContainText('証券口座は使用中です');
	await alertDialog.getByRole('button', { name: 'キャンセル' }).click();
	await expect(alertDialog).toBeHidden();
	await expect(page.getByRole('cell', { name: '特定口座（SBI）' })).toBeVisible();

	await cleanupSecurities(page);
});
