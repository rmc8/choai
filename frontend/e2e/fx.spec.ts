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

test('為替レートを登録して一覧・参照・換算を確認し、衝突・未登録エラーを表示する', async ({
	page
}) => {
	await connect(page);
	await page.goto('/fx');
	await expect(page.getByRole('heading', { name: '為替レート' })).toBeVisible();
	await expect(page.getByRole('tab', { name: '一覧・登録' })).toHaveAttribute(
		'aria-selected',
		'true'
	);

	// 登録
	await page.getByRole('button', { name: 'レートを登録' }).click();
	let dialog = page.getByRole('dialog');
	await dialog.locator('#fx-rate-date').fill('2025-05-01');
	await dialog.locator('#fx-rate-numerator').fill('15000');
	await dialog.locator('#fx-rate-denominator').fill('100');
	await dialog.locator('#fx-rate-source').fill('mufg-e2e');
	await dialog.locator('#fx-rate-acquired-on').fill('2025-05-02');
	await dialog.getByRole('button', { name: '登録' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: '15000 / 100' })).toBeVisible();
	await expect(page.getByRole('cell', { name: 'mufg-e2e' })).toBeVisible();

	// 衝突（同じ日付・種別・出所で別レート）は 409 をダイアログ内に表示
	await page.getByRole('button', { name: 'レートを登録' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#fx-rate-date').fill('2025-05-01');
	await dialog.locator('#fx-rate-numerator').fill('15100');
	await dialog.locator('#fx-rate-denominator').fill('100');
	await dialog.locator('#fx-rate-source').fill('mufg-e2e');
	await dialog.locator('#fx-rate-acquired-on').fill('2025-05-02');
	await dialog.getByRole('button', { name: '登録' }).click();
	await expect(dialog.getByRole('alert')).toContainText('競合');
	await dialog.getByRole('button', { name: 'キャンセル' }).click();
	await expect(dialog).toBeHidden();

	// 参照・換算タブ（?tab= 同期）
	await page.getByRole('tab', { name: '参照・換算' }).click();
	await expect(page).toHaveURL('/fx?tab=convert');

	const activePanel = page.getByRole('tabpanel', { name: '参照・換算' });
	await activePanel.locator('#fx-lookup-date').fill('2025-05-03');
	await activePanel.locator('#fx-lookup-source').fill('mufg-e2e');
	await activePanel.getByRole('button', { name: '参照する' }).click();
	await expect(activePanel.getByText('ずれあり')).toBeVisible();
	await expect(activePanel.getByRole('definition').filter({ hasText: '2025-05-01' })).toBeVisible();

	// 未登録のレート参照はエラーを表示
	await activePanel.locator('#fx-lookup-source').fill('missing-source');
	await activePanel.getByRole('button', { name: '参照する' }).click();
	await expect(activePanel.getByRole('alert').first()).toBeVisible();

	// 換算: 12.34 USD (1234 cents) * 15000 / 100 = 1851 円
	await activePanel.locator('#fx-convert-amount').fill('1234');
	await activePanel.locator('#fx-convert-date').fill('2025-05-01');
	await activePanel.locator('#fx-convert-source').fill('mufg-e2e');
	await activePanel.getByRole('button', { name: '換算する' }).click();
	await expect(activePanel.getByText('1,851 円')).toBeVisible();
	await expect(activePanel.getByText('一致', { exact: true }).first()).toBeVisible();

	// CSV 取込
	await page.getByRole('tab', { name: '一覧・登録' }).click();
	await page.getByRole('button', { name: 'CSV 取込' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#fx-import-source').fill('mufg-csv-e2e');
	await dialog.locator('#fx-import-acquired-on').fill('2025-06-02');
	await dialog.locator('#fx-import-file').setInputFiles({
		name: 'rates.csv',
		mimeType: 'text/csv',
		buffer: Buffer.from('date,base,quote,kind,numerator,denominator\n2025-06-01,USD,JPY,ttm,14550,100\n', 'utf8')
	});
	await dialog.getByRole('button', { name: '取り込む' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: '14550 / 100' })).toBeVisible();
	await expect(page.getByRole('cell', { name: 'mufg-csv-e2e' })).toBeVisible();
});
