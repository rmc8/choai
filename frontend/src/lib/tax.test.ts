import { describe, expect, it } from 'vitest';
import {
	buildForeignTaxCreditRequest,
	buildIncomeTaxRequest,
	DEFAULT_TAX_YEAR,
	defaultCarryoverDraft,
	defaultForeignCreditDraft,
	defaultIncomeDraft,
	hasForeignCredit,
	incomeEvidence,
	mergeEvidence,
	type ForeignCreditDraft,
	type IncomeDraft
} from '#lib/tax';
import type { ForeignTaxCreditResult, IncomeTaxResult } from '#lib/api/types';

function emptyCredit(): ForeignTaxCreditResult {
	return {
		adjusted_foreign_income: 0,
		income_tax_limit: 0,
		reconstruction_tax_limit: 0,
		prefectural_tax_limit: 0,
		municipal_tax_limit: 0,
		local_tax_limit: 0,
		income_tax_credit: 0,
		reconstruction_tax_credit: 0,
		prefectural_tax_credit: 0,
		municipal_tax_credit: 0,
		carried_income_tax_credit: 0,
		carried_prefectural_tax_credit: 0,
		carried_municipal_tax_credit: 0,
		excess_current_year: 0,
		income_margin_current_year: 0,
		prefectural_margin_current_year: 0,
		municipal_margin_current_year: 0,
		carryover_used: [],
		carryover_out: [],
		assumptions: [],
		sources: [],
		disclaimer: ''
	};
}

describe('既定値', () => {
	it('所得税は 2025 年・金額空欄・なし区分で始まる', () => {
		const draft = defaultIncomeDraft();
		expect(DEFAULT_TAX_YEAR).toBe(2025);
		expect(draft.tax_year).toBe('2025');
		expect(draft.salary_revenue).toBe('');
		expect(draft.blue_deduction).toBe('none');
		expect(draft.medical.method).toBe('auto');
		expect(draft.income_adjustment_eligible).toBe(false);
	});

	it('外国税額控除は指定都市以外・繰越なしで始まる', () => {
		const draft = defaultForeignCreditDraft(2026);
		expect(draft.tax_year).toBe('2026');
		expect(draft.local_tax_residence).toBe('non_designated_city');
		expect(draft.carryovers).toEqual([]);
		expect(defaultCarryoverDraft().year).toBe('');
	});
});

describe('buildIncomeTaxRequest', () => {
	it('金額を整数へ変換し、区分・真偽値をそのまま組み立てる', () => {
		const draft: IncomeDraft = {
			...defaultIncomeDraft(),
			salary_revenue: '5,000,000',
			income_adjustment_eligible: true,
			business_revenue: '１２０００００',
			business_expenses: '300,000',
			blue_deduction: 'sixty_five_man',
			misc_income: '',
			social_insurance: ' 500000 ',
			small_business_mutual_aid: '240,000',
			life_insurance: {
				general_new: '120,000',
				general_old: '',
				medical_care: '50,000',
				pension_new: '80,000',
				pension_old: '40,000'
			},
			dependent_under_23: true,
			earthquake_insurance: '25,000',
			old_long_term_insurance: '0',
			medical: {
				expenses: '200,000',
				reimbursed: '50,000',
				self_medication_expenses: '12,000',
				self_medication_eligible: true,
				method: 'normal'
			},
			donations: '10,000',
			other_deductions: '',
			withholding_tax: '100,000'
		};
		const result = buildIncomeTaxRequest(draft);
		expect(result).toEqual({
			ok: true,
			input: {
				tax_year: 2025,
				salary_revenue: 5_000_000,
				income_adjustment_eligible: true,
				business_revenue: 1_200_000,
				business_expenses: 300_000,
				blue_deduction: 'sixty_five_man',
				misc_income: 0,
				social_insurance: 500_000,
				small_business_mutual_aid: 240_000,
				life_insurance: {
					general_new: 120_000,
					general_old: 0,
					medical_care: 50_000,
					pension_new: 80_000,
					pension_old: 40_000
				},
				dependent_under_23: true,
				earthquake_insurance: 25_000,
				old_long_term_insurance: 0,
				medical: {
					expenses: 200_000,
					reimbursed: 50_000,
					self_medication_expenses: 12_000,
					self_medication_eligible: true,
					method: 'normal'
				},
				donations: 10_000,
				other_deductions: 0,
				withholding_tax: 100_000
			}
		});
	});

	it('全角数字も解釈する', () => {
		const draft = { ...defaultIncomeDraft(), salary_revenue: '５００００００' };
		const result = buildIncomeTaxRequest(draft);
		expect(result.ok).toBe(true);
		if (result.ok) expect(result.input.salary_revenue).toBe(5_000_000);
	});

	it('非数値・負値は項目名つきのエラー', () => {
		for (const value of ['abc', '-100', '1.5']) {
			const result = buildIncomeTaxRequest({ ...defaultIncomeDraft(), salary_revenue: value });
			expect(result).toEqual({
				ok: false,
				message: '給与収入は 0 以上の整数で入力してください'
			});
		}
		const life = buildIncomeTaxRequest({
			...defaultIncomeDraft(),
			life_insurance: { ...defaultIncomeDraft().life_insurance, medical_care: 'x' }
		});
		expect(life).toEqual({
			ok: false,
			message: '介護医療保険料は 0 以上の整数で入力してください'
		});
		const medical = buildIncomeTaxRequest({
			...defaultIncomeDraft(),
			medical: { ...defaultIncomeDraft().medical, reimbursed: '-' }
		});
		expect(medical).toEqual({
			ok: false,
			message: '保険金等の補てん額は 0 以上の整数で入力してください'
		});
	});

	it('年分が空・非数値ならエラー', () => {
		expect(buildIncomeTaxRequest({ ...defaultIncomeDraft(), tax_year: '' })).toEqual({
			ok: false,
			message: '年分を整数で入力してください'
		});
		expect(buildIncomeTaxRequest({ ...defaultIncomeDraft(), tax_year: '令和7' })).toEqual({
			ok: false,
			message: '年分を整数で入力してください'
		});
	});
});

describe('buildForeignTaxCreditRequest', () => {
	it('金額と繰越行を数値へ変換する', () => {
		const draft: ForeignCreditDraft = {
			...defaultForeignCreditDraft(),
			income_tax_before_credit: '500,000',
			reconstruction_tax_before_credit: '10,500',
			total_income_amount: '6,000,000',
			foreign_income: '1,000,000',
			foreign_tax_paid: '200,000',
			local_tax_residence: 'designated_city',
			carryovers: [
				{
					year: '2024',
					excess: '50,000',
					income_margin: '10,000',
					prefectural_margin: '3,000',
					municipal_margin: ''
				}
			]
		};
		expect(buildForeignTaxCreditRequest(draft)).toEqual({
			ok: true,
			input: {
				tax_year: 2025,
				income_tax_before_credit: 500_000,
				reconstruction_tax_before_credit: 10_500,
				total_income_amount: 6_000_000,
				foreign_income: 1_000_000,
				foreign_tax_paid: 200_000,
				local_tax_residence: 'designated_city',
				carryovers: [
					{
						year: 2024,
						excess: 50_000,
						income_margin: 10_000,
						prefectural_margin: 3_000,
						municipal_margin: 0
					}
				]
			}
		});
	});

	it('繰越行が空でも組み立てられる', () => {
		const result = buildForeignTaxCreditRequest(defaultForeignCreditDraft());
		expect(result.ok).toBe(true);
		if (result.ok) expect(result.input.carryovers).toEqual([]);
	});

	it('繰越行の年・金額が不正なら行番号つきのエラー', () => {
		const base = defaultForeignCreditDraft();
		expect(
			buildForeignTaxCreditRequest({
				...base,
				carryovers: [{ ...defaultCarryoverDraft(), year: '', excess: '1' }]
			})
		).toEqual({ ok: false, message: '繰越 1 行目の年を整数で入力してください' });
		expect(
			buildForeignTaxCreditRequest({
				...base,
				carryovers: [
					{ ...defaultCarryoverDraft(), year: '2023', excess: '1' },
					{ ...defaultCarryoverDraft(), year: '2024', excess: 'x' }
				]
			})
		).toEqual({
			ok: false,
			message: '繰越 2 行目の控除限度超過額は 0 以上の整数で入力してください'
		});
	});
});

describe('hasForeignCredit', () => {
	it('すべて 0 で繰越も空なら false', () => {
		expect(hasForeignCredit(null)).toBe(false);
		expect(hasForeignCredit(emptyCredit())).toBe(false);
	});

	it('非 0 の項目・繰越が 1 つでもあれば true', () => {
		expect(hasForeignCredit({ ...emptyCredit(), income_tax_credit: 1 })).toBe(true);
		expect(hasForeignCredit({ ...emptyCredit(), income_margin_current_year: 1 })).toBe(true);
		expect(
			hasForeignCredit({
				...emptyCredit(),
				carryover_used: [{ year: 2024, income_tax: 0, prefectural_tax: 0, municipal_tax: 0 }]
			})
		).toBe(true);
		expect(
			hasForeignCredit({
				...emptyCredit(),
				carryover_out: [
					{
						year: 2026,
						excess: 0,
						income_margin: 0,
						prefectural_margin: 0,
						municipal_margin: 0
					}
				]
			})
		).toBe(true);
	});
});

describe('mergeEvidence', () => {
	const source = { law: '所得税法 120 条', url: 'https://example.com/120', checked: '2025-05-01' };

	it('出典・前提・免責の重複を除いてまとめる', () => {
		const merged = mergeEvidence(
			{ sources: [source], assumptions: ['A'], disclaimer: '免責1' },
			{
				sources: [source, { ...source, law: '所得税法 95 条' }],
				assumptions: ['A', 'B'],
				disclaimer: '免責1'
			}
		);
		expect(merged.sources).toHaveLength(2);
		expect(merged.assumptions).toEqual(['A', 'B']);
		expect(merged.disclaimer).toBe('免責1');
	});

	it('免責が異なれば空行でつなぎ、空文字は落とす', () => {
		const merged = mergeEvidence(
			{ sources: [], assumptions: [], disclaimer: ' ' },
			{ sources: [], assumptions: [], disclaimer: '免責1' },
			{ sources: [], assumptions: [], disclaimer: '免責2' }
		);
		expect(merged.disclaimer).toBe('免責1\n\n免責2');
	});
});

describe('incomeEvidence', () => {
	it('所得税分に外国税額控除分を併記する', () => {
		const result = {
			sources: [{ law: '所得税法', url: 'https://example.com/a', checked: '2025-05-01' }],
			assumptions: ['前提1'],
			disclaimer: '免責',
			foreign_tax_credit: {
				...emptyCredit(),
				sources: [{ law: '所得税法', url: 'https://example.com/a', checked: '2025-05-01' }],
				assumptions: ['前提2'],
				disclaimer: '外国税の免責'
			}
		} as unknown as IncomeTaxResult;
		const evidence = incomeEvidence(result);
		expect(evidence.sources).toHaveLength(1);
		expect(evidence.assumptions).toEqual(['前提1', '前提2']);
		expect(evidence.disclaimer).toBe('免責\n\n外国税の免責');
	});
});
