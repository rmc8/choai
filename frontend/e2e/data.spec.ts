import { existsSync, readFileSync, unlinkSync } from 'node:fs';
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

async function ensureLedgerReady(page: Page): Promise<void> {
	const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };
	await page.request.post('/v1/fiscal-years', { headers, data: { year: 2025 } });
	for (const account of [
		{ code: '1010', name: '普通預金', category: 'asset' },
		{ code: '4010', name: '売上高', category: 'revenue' },
		{ code: '5010', name: '消耗品費', category: 'expense' }
	]) {
		await page.request.post('/v1/accounts', { headers, data: account });
	}
}

test('CSV 取込をプレビュー・適用し、履歴更新と不正行エラーを確認する', async ({ page }) => {
	await connect(page);
	await ensureLedgerReady(page);
	const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };
	const createdJournalIds: number[] = [];

	try {
		await page.goto('/data?tab=import');
		await expect(page.getByRole('heading', { name: 'データ管理' })).toBeVisible();
		await expect(page.getByRole('tab', { name: 'CSV 取込' })).toHaveAttribute(
			'aria-selected',
			'true'
		);

		const applyButton = page.getByRole('button', { name: '適用する' });
		await expect(applyButton).toBeDisabled();

		await page.locator('#import-source').fill('mufg-e2e');
		await page.locator('#import-base-account').click();
		await page.getByRole('option', { name: '1010 普通預金' }).click();
		await page.locator('#import-positive-counter-account').click();
		await page.getByRole('option', { name: '4010 売上高' }).click();
		await page.locator('#import-negative-counter-account').click();
		await page.getByRole('option', { name: '5010 消耗品費' }).click();
		await page.locator('#import-date-column').fill('日付');
		await page.locator('#import-amount-column').fill('金額');
		await page.locator('#import-description-column').fill('摘要');

		const validCsv = ['日付,金額,摘要', '2025-04-01,50000,売上入金E2E', '2025-04-02,-3000,事務用品E2E'].join(
			'\n'
		);
		await page.locator('#import-file').setInputFiles({
			name: 'bank-valid.csv',
			mimeType: 'text/csv',
			buffer: Buffer.from(validCsv, 'utf8')
		});

		await page.getByRole('button', { name: 'プレビュー' }).click();
		await expect(page.getByRole('cell', { name: '売上入金E2E', exact: true })).toBeVisible();
		await expect(page.getByRole('cell', { name: '事務用品E2E', exact: true })).toBeVisible();
		await expect(applyButton).toBeEnabled();

		await applyButton.click();
		await expect(page.getByText('2 件', { exact: true }).first()).toBeVisible();
		await expect(page.getByRole('cell', { name: 'bank-valid.csv' })).toBeVisible();

		// 後始末用に取込で作った仕訳 ID を控える
		const journalsRes = await page.request.get('/v1/journals?fiscal_year=2025', { headers });
		const journals = (await journalsRes.json()) as { id: number; source: string }[];
		for (const journal of journals) {
			if (journal.source === 'import:mufg-e2e') createdJournalIds.push(journal.id);
		}
		expect(createdJournalIds).toHaveLength(2);

		// 不正行を含む CSV をプレビュー → 適用で 422 details（行番号つき）を表示する
		const invalidCsv = ['日付,金額,摘要', '2025-04-03,notanumber,壊れた行'].join('\n');
		await page.locator('#import-file').setInputFiles({
			name: 'bank-invalid.csv',
			mimeType: 'text/csv',
			buffer: Buffer.from(invalidCsv, 'utf8')
		});
		await expect(applyButton).toBeDisabled();
		await page.getByRole('button', { name: 'プレビュー' }).click();
		await expect(page.getByText('壊れた行')).toBeVisible();
		await applyButton.click();
		await expect(page.getByRole('alert').first()).toContainText('2 行目');
	} finally {
		for (const id of createdJournalIds) {
			await page.request.delete(`/v1/journals/${id}?reason=e2e-cleanup`, { headers });
		}
	}
});

test('バックアップ作成と JSON/CSV エクスポートが動作する', async ({ page }) => {
	await connect(page);
	const backupPath = join(tmpdir(), `choai-e2e-backup-${Date.now()}.sqlite`);

	try {
		await page.goto('/data?tab=backup');
		await expect(page.getByRole('tab', { name: 'バックアップ・エクスポート' })).toHaveAttribute(
			'aria-selected',
			'true'
		);

		// 相対パスは 400
		await page.locator('#backup-dest').fill('relative.sqlite');
		await page.getByRole('button', { name: 'バックアップを作成' }).click();
		await expect(page.getByRole('alert').first()).toContainText('絶対パス');

		// 正常作成
		await page.locator('#backup-dest').fill(backupPath);
		await page.getByRole('button', { name: 'バックアップを作成' }).click();
		await expect(page.getByText(`作成済み: ${backupPath}`)).toBeVisible();
		expect(existsSync(backupPath)).toBe(true);

		// 同名パスは 409
		await page.getByRole('button', { name: 'バックアップを作成' }).click();
		await expect(page.getByRole('alert').first()).toContainText('既にファイル');

		// JSON ダウンロード
		const jsonDownloadPromise = page.waitForEvent('download');
		await page.getByRole('button', { name: 'JSON をダウンロード' }).click();
		const jsonDownload = await jsonDownloadPromise;
		expect(jsonDownload.suggestedFilename()).toBe('choai-export.json');

		// CSV ダウンロード
		const csvDownloadPromise = page.waitForEvent('download');
		await page.getByRole('button', { name: 'CSV をダウンロード' }).click();
		const csvDownload = await csvDownloadPromise;
		expect(csvDownload.suggestedFilename()).toBe('choai-accounts.csv');
	} finally {
		if (existsSync(backupPath)) unlinkSync(backupPath);
	}
});
