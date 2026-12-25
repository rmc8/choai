import { readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test, type Page } from '@playwright/test';

const tokenFile = process.env.E2E_TOKEN_FILE ?? join(tmpdir(), 'choai-e2e-token');

async function connect(page: Page): Promise<void> {
	const token = readFileSync(tokenFile, 'utf8').trim();
	await page.goto('/setup');
	await page.locator('#token').fill(token);
	await page.getByRole('button', { name: '接続' }).click();
	await expect(page).toHaveURL('/');
}

test('所得税の計算で申告納税額・内訳・根拠が表示され、エラーと保存なしを確かめる', async ({
	page
}) => {
	await connect(page);
	await page.goto('/tax');
	await expect(page.getByRole('heading', { name: '税額計算' })).toBeVisible();

	const form = page.locator('form:visible');
	await expect(form.locator('#income-tax-year')).toHaveValue('2025');
	await form.locator('#income-salary-revenue').fill('5000000');
	await form.locator('#income-social-insurance').fill('500000');
	await form.getByRole('button', { name: '計算する' }).click();

	await expect(page.getByText('令和7年分 所得税の計算結果')).toBeVisible();
	await expect(page.getByText('申告納税額（納付）')).toBeVisible();
	await expect(page.getByText('143,400 円').first()).toBeVisible();
	await expect(page.getByRole('row', { name: /合計所得金額/ })).toContainText('3,560,000');
	await expect(page.getByRole('row', { name: /所得控除合計/ })).toContainText('1,180,000');
	await expect(page.getByRole('heading', { name: '根拠' })).toBeVisible();
	await expect(page.getByRole('heading', { name: '出典' })).toBeVisible();
	await expect(page.getByRole('heading', { name: '前提' })).toBeVisible();

	// 対応外の年分はサーバーのメッセージを表示する
	await form.locator('#income-tax-year').fill('2024');
	await form.getByRole('button', { name: '計算する' }).click();
	await expect(page.getByRole('alert').first()).toContainText('対応していない年分');

	// 非数値の金額はフォーム内エラー
	await form.locator('#income-tax-year').fill('2025');
	await form.locator('#income-salary-revenue').fill('abc');
	await form.getByRole('button', { name: '計算する' }).click();
	await expect(page.getByRole('alert').first()).toContainText(
		'給与収入は 0 以上の整数で入力してください'
	);

	// リロードで入力・結果が消える（保存していない）
	await page.reload();
	await expect(page.locator('form:visible').locator('#income-salary-revenue')).toHaveValue('');
	await expect(page.getByText('所得税の計算結果')).toHaveCount(0);
});

test('外国税額控除の計算で繰越行の追加・削除と結果・根拠が表示される', async ({ page }) => {
	await connect(page);
	await page.goto('/tax?tab=foreign');
	await expect(page.getByRole('tab', { name: '外国税額控除' })).toHaveAttribute(
		'aria-selected',
		'true'
	);

	const form = page.locator('form:visible');
	await form.locator('#foreign-income-tax-before-credit').fill('500000');
	await form.locator('#foreign-reconstruction-tax-before-credit').fill('10500');
	await form.locator('#foreign-total-income-amount').fill('6000000');
	await form.locator('#foreign-foreign-income').fill('1000000');
	await form.locator('#foreign-foreign-tax-paid').fill('200000');

	// 繰越行の追加・削除
	await form.getByRole('button', { name: '繰越を追加' }).click();
	await expect(form.locator('#carryover-0-year')).toBeVisible();
	await form.getByRole('button', { name: '繰越 1 行目を削除' }).click();
	await expect(form.locator('#carryover-0-year')).toHaveCount(0);

	await form.getByRole('button', { name: '繰越を追加' }).click();
	await form.locator('#carryover-0-year').fill('2024');
	await form.locator('#carryover-0-excess').fill('50000');
	await form.locator('#carryover-0-income-margin').fill('10000');
	await form.locator('#carryover-0-prefectural-margin').fill('3000');
	await form.locator('#carryover-0-municipal-margin').fill('3000');

	await form.getByRole('button', { name: '計算する' }).click();
	await expect(page.getByText('外国税額控除の計算結果')).toBeVisible();
	await expect(page.getByText('控除額合計（当年 + 繰越）')).toBeVisible();
	await expect(
		page.getByRole('row', { name: /^所得税の控除限度額\s+83,333$/ })
	).toBeVisible();
	await expect(page.getByText('繰越控除で控除した額')).toBeVisible();
	await expect(page.getByRole('heading', { name: '翌年への繰越' })).toBeVisible();
	await expect(page.getByRole('heading', { name: '根拠' })).toBeVisible();

	// タブ切替は URL の ?tab= に同期する
	await page.getByRole('tab', { name: '所得税' }).click();
	await expect(page).toHaveURL('/tax?tab=income');
	await page.getByRole('tab', { name: '外国税額控除' }).click();
	await expect(page).toHaveURL('/tax?tab=foreign');

	// リロードで入力・結果が消える
	await page.reload();
	await expect(
		page.locator('form:visible').locator('#foreign-income-tax-before-credit')
	).toHaveValue('');
	await expect(page.getByText('外国税額控除の計算結果')).toHaveCount(0);
});
