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

test('証券タブで証券税を計算し所得税へ引き継ぎ、リロードで消える', async ({ page }) => {
	await connect(page);
	const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };
	const accountResponse = await page.request.post('/v1/securities/accounts', {
		headers,
		data: { name: '特定口座（SBI）', broker: 'SBI証券', kind: 'specified_withholding' }
	});
	expect(accountResponse.status()).toBe(201);
	const account = (await accountResponse.json()) as { id: number };
	const instrumentResponse = await page.request.post('/v1/securities/instruments', {
		headers,
		data: {
			symbol: 'VT',
			name: 'バンガード・トータル・ワールド',
			kind: 'foreign_listed_stock',
			currency: 'USD'
		}
	});
	expect(instrumentResponse.status()).toBe(201);
	const instrument = (await instrumentResponse.json()) as { id: number };
	const incomeResponse = await page.request.post('/v1/securities/income', {
		headers,
		data: {
			account_id: account.id,
			instrument_id: instrument.id,
			kind: 'dividend',
			paid_on: '2025-03-15',
			gross_amount: 2500,
			foreign_tax: 375,
			fx: {
				rate_date: '2025-03-15',
				kind: 'ttm',
				source: 'mufg-ttm',
				numerator: 14950,
				denominator: 100,
				rounding: 'floor'
			},
			withholding_tax: 0
		}
	});
	expect(incomeResponse.status()).toBe(201);
	const income = (await incomeResponse.json()) as { id: number };

	try {
		await page.goto('/tax?tab=securities');
		await expect(page.getByRole('tab', { name: '証券' })).toHaveAttribute('aria-selected', 'true');
		await expect(page.getByText('証券税の計算', { exact: true })).toBeVisible();
		await expect(page.getByText('特定口座（SBI）')).toBeVisible();

		const form = page.locator('form:visible');
		// 対応外の年分はサーバーのメッセージを表示する
		await form.locator('#securities-tax-year').fill('2024');
		await form.getByRole('button', { name: '計算する' }).click();
		await expect(page.getByRole('alert').first()).toContainText('のみ対応しています');

		await form.locator('#securities-tax-year').fill('2025');
		await form.getByRole('button', { name: '計算する' }).click();
		await expect(page.getByText('2025 年分 証券税の計算結果')).toBeVisible();
		await expect(page.getByText('申告納税額（納付）', { exact: true })).toBeVisible();
		await expect(page.getByRole('row', { name: /申告分離課税の配当所得等/ })).toContainText(
			'3,737'
		);
		const dividendRow = page.getByRole('row', { name: /VT バンガード・トータル・ワールド/ });
		await expect(dividendRow).toContainText('配当金');
		await expect(dividendRow).toContainText('申告分離課税');
		await expect(page.getByRole('heading', { name: '根拠' })).toBeVisible();

		await page.getByRole('button', { name: '所得税の計算へ引き継ぐ' }).click();
		await expect(page).toHaveURL('/tax?tab=income&year=2025');
		await expect(page.getByText('証券台帳の計算結果を引き継ぎ中（2025 年分）')).toBeVisible();
		const incomeForm = page.locator('form:visible');
		await expect(incomeForm.locator('#income-tax-year')).toHaveValue('2025');
		await expect(incomeForm.locator('#income-rsu-foreign-income')).toBeVisible();
		await incomeForm.locator('#income-salary-revenue').fill('5000000');
		await incomeForm.getByRole('button', { name: '計算する' }).click();
		await expect(page.getByText('所得税の計算結果')).toBeVisible();
		await expect(page.getByRole('row', { name: /分離課税分の所得税/ })).toContainText('450');
		await expect(
			page.getByRole('heading', { name: '外国税額控除', exact: true })
		).toBeVisible();

		// リロードで引き継ぎ・入力・結果が消える（保存していない）
		await page.reload();
		await expect(page.getByText('証券台帳の計算結果を引き継ぎ中')).toHaveCount(0);
		await expect(page.locator('form:visible').locator('#income-rsu-foreign-income')).toHaveCount(0);
		await expect(page.getByText('所得税の計算結果')).toHaveCount(0);
	} finally {
		await page.request.delete(`/v1/securities/income/${income.id}`, { headers });
		await page.request.delete(`/v1/securities/accounts/${account.id}`, { headers });
		await page.request.delete(`/v1/securities/instruments/${instrument.id}`, { headers });
	}
});

test('所得税タブから申告書の欄へ割り当て、証券引き継ぎ時は第三表も表示される', async ({
	page
}) => {
	await connect(page);
	const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };
	const accountResponse = await page.request.post('/v1/securities/accounts', {
		headers,
		data: { name: '特定口座（申告書E2E）', broker: 'SBI証券', kind: 'specified_withholding' }
	});
	expect(accountResponse.status()).toBe(201);
	const account = (await accountResponse.json()) as { id: number };
	const instrumentResponse = await page.request.post('/v1/securities/instruments', {
		headers,
		data: {
			symbol: 'E2EF',
			name: 'E2E 外国株式',
			kind: 'foreign_listed_stock',
			currency: 'USD'
		}
	});
	expect(instrumentResponse.status()).toBe(201);
	const instrument = (await instrumentResponse.json()) as { id: number };
	const incomeResponse = await page.request.post('/v1/securities/income', {
		headers,
		data: {
			account_id: account.id,
			instrument_id: instrument.id,
			kind: 'dividend',
			paid_on: '2025-03-15',
			gross_amount: 2500,
			foreign_tax: 375,
			fx: {
				rate_date: '2025-03-15',
				kind: 'ttm',
				source: 'mufg-ttm',
				numerator: 14950,
				denominator: 100,
				rounding: 'floor'
			},
			withholding_tax: 0
		}
	});
	expect(incomeResponse.status()).toBe(201);
	const income = (await incomeResponse.json()) as { id: number };

	try {
		await page.goto('/tax?tab=securities');
		const securitiesForm = page.locator('form:visible');
		await securitiesForm.getByRole('button', { name: '計算する' }).click();
		await expect(page.getByText('2025 年分 証券税の計算結果')).toBeVisible();
		await page.getByRole('button', { name: '所得税の計算へ引き継ぐ' }).click();
		await expect(page).toHaveURL('/tax?tab=income&year=2025');

		const incomeForm = page.locator('form:visible');
		await incomeForm.locator('#income-salary-revenue').fill('5000000');
		await incomeForm.getByRole('button', { name: '計算する' }).click();
		await expect(page.getByText('所得税の計算結果')).toBeVisible();

		await page.getByRole('button', { name: '申告書の欄へ割り当てる' }).click();
		await expect(page.getByText('2025 年分 申告書の欄の割り当て')).toBeVisible();
		await expect(page.getByRole('button', { name: '印刷 / PDF で保存' })).toBeVisible();
		await expect(page.getByRole('heading', { name: '第一表', exact: true })).toBeVisible();
		await expect(page.getByRole('heading', { name: '第三表', exact: true })).toBeVisible();

		// 再計算したらマッピング結果をクリアする
		await incomeForm.getByRole('button', { name: '計算する' }).click();
		await expect(page.getByText('2025 年分 申告書の欄の割り当て')).toHaveCount(0);
	} finally {
		await page.request.delete(`/v1/securities/income/${income.id}`, { headers });
		await page.request.delete(`/v1/securities/accounts/${account.id}`, { headers });
		await page.request.delete(`/v1/securities/instruments/${instrument.id}`, { headers });
	}
});

test('消費税タブと住民税・ふるさと納税タブで計算と根拠表示ができる', async ({ page }) => {
	await connect(page);

	await page.goto('/tax?tab=consumption');
	await expect(page.getByRole('tab', { name: '消費税' })).toHaveAttribute('aria-selected', 'true');
	const consumptionPanel = page.getByRole('tabpanel', { name: '消費税' });
	await consumptionPanel.locator('#consumption-std-sales').fill('5500000');
	await consumptionPanel.getByRole('button', { name: '計算する' }).click();
	await expect(consumptionPanel.getByText('2025 年分 消費税の計算結果')).toBeVisible();
	await expect(consumptionPanel.getByText('100,000 円').first()).toBeVisible();

	await page.getByRole('tab', { name: '住民税・ふるさと納税' }).click();
	await expect(page).toHaveURL('/tax?tab=resident');
	const residentPanel = page.getByRole('tabpanel', { name: '住民税・ふるさと納税' });
	await residentPanel.locator('#resident-total-income').fill('4000000');
	await residentPanel.locator('#resident-deductions').fill('600000');
	await residentPanel.locator('#resident-furusato').fill('50000');
	await residentPanel.getByRole('button', { name: '計算する' }).click();
	await expect(residentPanel.getByText('2025 年分 住民税・ふるさと納税の計算結果')).toBeVisible();
	await expect(residentPanel.getByText('ふるさと納税 推定上限額（目安）')).toBeVisible();
	await expect(residentPanel.getByRole('heading', { name: '根拠' })).toBeVisible();

	await page.getByRole('tab', { name: '住宅ローン控除' }).click();
	await expect(page).toHaveURL('/tax?tab=housing');
	const housingPanel = page.getByRole('tabpanel', { name: '住宅ローン控除' });
	await housingPanel.locator('#housing-total-income').fill('6000000');
	await housingPanel.locator('#housing-loan-balance').fill('40000000');
	await housingPanel.locator('#housing-income-tax').fill('180000');
	await housingPanel.locator('#housing-resident-taxable').fill('4000000');
	await housingPanel.getByRole('button', { name: '計算する' }).click();
	await expect(housingPanel.getByText('2025 年居住 住宅ローン控除の計算結果')).toBeVisible();
	await expect(housingPanel.getByText('180,000 円').first()).toBeVisible();
	await expect(housingPanel.getByText('65,000 円').first()).toBeVisible();
});
