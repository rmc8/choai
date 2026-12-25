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

async function ensureAssetLedger(page: Page): Promise<void> {
	const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };
	await page.request.post('/v1/fiscal-years', { headers, data: { year: 2025 } });
	for (const account of [
		{ code: '1211', name: '工具器具備品', category: 'asset' },
		{ code: '1212', name: '減価償却累計額', category: 'asset' },
		{ code: '5212', name: '減価償却費', category: 'expense' }
	]) {
		await page.request.post('/v1/accounts', { headers, data: account });
	}
}

test('固定資産の登録・編集・スケジュール・記帳・再実行スキップ・削除 409 が動作する', async ({
	page
}) => {
	await connect(page);
	await ensureAssetLedger(page);

	await page.goto('/assets');
	await expect(page.getByRole('heading', { name: '固定資産' })).toBeVisible();
	await expect(page.getByRole('tab', { name: '資産一覧' })).toHaveAttribute(
		'aria-selected',
		'true'
	);

	// 登録
	await page.getByRole('button', { name: '固定資産を登録' }).click();
	let dialog = page.getByRole('dialog');
	await dialog.locator('#asset-name').fill('ノート PC E2E');
	await dialog.locator('#asset-acquisition-date').fill('2025-01-01');
	await dialog.locator('#asset-service-start-date').fill('2025-01-01');
	await dialog.locator('#asset-cost').fill('400000');
	await dialog.locator('#asset-useful-life').fill('4');
	await dialog.locator('#asset-account').click();
	await page.getByRole('listbox').last().getByRole('option', { name: '1211 工具器具備品' }).click();
	await dialog.locator('#asset-accumulated-account').click();
	await page.getByRole('listbox').last().getByRole('option', { name: '1212 減価償却累計額' }).click();
	await dialog.locator('#asset-expense-account').click();
	await page.getByRole('listbox').last().getByRole('option', { name: '5212 減価償却費' }).click();
	await dialog.getByRole('button', { name: '登録' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: 'ノート PC E2E' })).toBeVisible();

	// 編集
	const assetRow = page.getByRole('row', { name: /ノート PC E2E/ });
	await assetRow.getByRole('button', { name: '編集' }).click();
	dialog = page.getByRole('dialog');
	await dialog.locator('#asset-name').fill('MacBook Pro E2E');
	await dialog.getByRole('button', { name: '更新' }).click();
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('cell', { name: 'MacBook Pro E2E' })).toBeVisible();

	// スケジュール
	const editedRow = page.getByRole('row', { name: /MacBook Pro E2E/ });
	await editedRow.getByRole('button', { name: 'スケジュール' }).click();
	dialog = page.getByRole('dialog');
	await expect(dialog.getByText('償却スケジュール：MacBook Pro E2E')).toBeVisible();
	await dialog.locator('#schedule-through-year').fill('2027');
	await dialog.getByRole('button', { name: '表示' }).click();
	await expect(dialog.getByRole('cell', { name: '2025' })).toBeVisible();
	await expect(dialog.getByRole('cell', { name: '2027' })).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(dialog).toBeHidden();

	// 記帳
	await page.getByRole('tab', { name: '減価償却' }).click();
	await expect(page).toHaveURL(/\/assets\?tab=depreciation/);
	await page.getByRole('button', { name: '減価償却費を記帳' }).click();
	await expect(page.getByText('1 件', { exact: true }).first()).toBeVisible();
	await expect(page.getByRole('cell', { name: 'MacBook Pro E2E' })).toBeVisible();

	// 再実行はスキップ
	await page.getByRole('button', { name: '減価償却費を記帳' }).click();
	await expect(page.getByText('0 件', { exact: true }).first()).toBeVisible();

	// 記帳済み資産の削除は 409
	await page.getByRole('tab', { name: '資産一覧' }).click();
	await page.getByRole('row', { name: /MacBook Pro E2E/ }).getByRole('button', { name: '削除' }).click();
	const alertDialog = page.getByRole('alertdialog');
	await alertDialog.getByRole('button', { name: '削除する' }).click();
	await expect(alertDialog.getByRole('alert')).toContainText('使用中');
	await alertDialog.getByRole('button', { name: 'キャンセル' }).click();
});
