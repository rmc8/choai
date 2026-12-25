import { readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';

declare global {
	interface Window {
		__CHOAI_DESKTOP__?: { token?: string };
	}
}

const tokenFile = process.env.E2E_TOKEN_FILE ?? join(tmpdir(), 'choai-e2e-token');

test('セットアップから仕訳登録・決算書表示まで通る', async ({ page }) => {
	const token = readFileSync(tokenFile, 'utf8').trim();
	await page.goto('/setup');
	await page.locator('#token').fill(token);
	await page.getByRole('button', { name: '接続' }).click();
	await expect(page).toHaveURL('/');
	await expect(page.getByRole('heading', { name: 'ダッシュボード' })).toBeVisible();
	await expect(page.getByText('帳簿は整っています')).toBeVisible();

	// 会計年度
	await page.goto('/fiscal-years');
	await page.getByRole('button', { name: '年度を作成' }).click();
	const yearDialog = page.getByRole('dialog');
	await yearDialog.locator('#year').fill('2025');
	await yearDialog.getByRole('button', { name: '作成' }).click();
	await expect(page.getByRole('cell', { name: '2025 年分' })).toBeVisible();

	// 勘定科目
	await page.goto('/accounts');
	async function createAccount(code: string, name: string, category?: string): Promise<void> {
		await page.getByRole('button', { name: '科目を作成' }).click();
		const dialog = page.getByRole('dialog');
		await dialog.locator('#account-code').fill(code);
		await dialog.locator('#account-name').fill(name);
		if (category !== undefined) {
			await dialog.locator('#account-category').click();
			await page.getByRole('option', { name: category }).click();
		}
		await dialog.getByRole('button', { name: '作成' }).click();
		await expect(dialog).toBeHidden();
	}
	await createAccount('1001', '現金');
	await createAccount('4001', '売上', '収益');
	await expect(page.getByRole('cell', { name: '1001' })).toBeVisible();
	await expect(page.getByRole('cell', { name: '4001' })).toBeVisible();

	// 仕訳登録
	await page.goto('/journals/new?year=2025');
	await page.locator('#journal-description').fill('売上');
	await page.locator('#line-account-0').click();
	await page.getByRole('option', { name: '1001 現金' }).click();
	await page.locator('#line-amount-0').fill('1000');
	await page.locator('#line-account-1').click();
	await page.getByRole('option', { name: '4001 売上' }).click();
	await page.locator('#line-amount-1').fill('1000');
	await page.getByRole('button', { name: '登録', exact: true }).click();
	await expect(page).toHaveURL('/journals?year=2025');
	await expect(page.getByRole('cell', { name: '売上' }).first()).toBeVisible();

	// 決算書（損益計算書）
	await page.goto('/reports?year=2025');
	await page.getByRole('tab', { name: '損益計算書' }).click();
	const pl = page.getByRole('tabpanel', { name: '損益計算書' });
	await expect(pl.getByText('2025 年分 損益計算書')).toBeVisible();
	await expect(pl.getByRole('row', { name: /4001 売上/ })).toContainText('1,000');
});

test('デスクトップの初期化スクリプト注入ではトークン入力なしでダッシュボードが開く', async ({ page }) => {
	const token = readFileSync(tokenFile, 'utf8').trim();
	await page.addInitScript((value: string) => {
		window.__CHOAI_DESKTOP__ = Object.freeze({ token: value });
	}, token);

	await page.goto('/');
	await expect(page).toHaveURL('/');
	await expect(page.getByRole('heading', { name: 'ダッシュボード' })).toBeVisible();
	expect(await page.evaluate(() => localStorage.getItem('choai.token'))).toBe(token);
	expect(await page.evaluate(() => window.__CHOAI_DESKTOP__)).toBeUndefined();
});
