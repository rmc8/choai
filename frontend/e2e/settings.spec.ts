import { readFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, test } from '@playwright/test';

const tokenFile = process.env.E2E_TOKEN_FILE ?? join(tmpdir(), 'choai-e2e-token');

test('設定画面でAPIキーを発行し、認証に使い、失効できる', async ({ page, request }) => {
	const token = readFileSync(tokenFile, 'utf8').trim();
	await page.goto('/setup');
	await page.locator('#token').fill(token);
	await page.getByRole('button', { name: '接続' }).click();
	await expect(page).toHaveURL('/');

	await page.goto('/settings');
	await expect(page.getByRole('heading', { name: '設定' })).toBeVisible();
	await expect(page.getByText('APIキーはまだありません。')).toBeVisible();

	await page.locator('#api-key-name').fill('テスト用キー');
	await page.getByRole('button', { name: '発行', exact: true }).click();

	const issued = page.locator('code', { hasText: /^choai_/ });
	await expect(issued).toBeVisible();
	const plaintext = (await issued.textContent())?.trim() ?? '';
	expect(plaintext).toMatch(/^choai_[0-9a-f]{64}$/);
	await expect(page.getByText('このキーは再表示できません。')).toBeVisible();

	const row = page.getByRole('listitem').filter({ hasText: 'テスト用キー' });
	await expect(row).toBeVisible();
	await expect(row).toContainText(plaintext.slice(0, 12));
	await expect(row).toContainText('有効');

	// 発行したキーでAPIを認証できる。
	const authed = await request.get('/v1/fiscal-years', {
		headers: { Authorization: `Bearer ${plaintext}` }
	});
	expect(authed.status()).toBe(200);

	await row.getByRole('button', { name: '失効' }).click();
	await expect(row).toContainText('失効済み');

	const rejected = await request.get('/v1/fiscal-years', {
		headers: { Authorization: `Bearer ${plaintext}` }
	});
	expect(rejected.status()).toBe(401);
});

test('設定画面にMCPの接続設定が表示される', async ({ page }) => {
	const token = readFileSync(tokenFile, 'utf8').trim();
	await page.goto('/setup');
	await page.locator('#token').fill(token);
	await page.getByRole('button', { name: '接続' }).click();
	await expect(page).toHaveURL('/');

	await page.goto('/settings');
	await expect(page.locator('[data-slot="card-title"]', { hasText: 'MCP' })).toBeVisible();
	await expect(page.locator('code', { hasText: /\/mcp$/ })).toBeVisible();
	await expect(page.locator('pre')).toContainText('"url":');
	await expect(page.locator('pre')).toContainText('"Authorization": "Bearer <APIキー>"');
});
