import { describe, expect, it } from 'vitest';
import {
	buildConsumptionTaxRequest,
	buildHousingLoanCreditRequest,
	buildResidentTaxRequest,
	defaultSimplifiedSaleDraft
} from '#lib/tax-extra';

describe('buildConsumptionTaxRequest', () => {
	it('2割特例と本則課税のリクエストを組み立てる', () => {
		expect(
			buildConsumptionTaxRequest({
				tax_year: '2025',
				method: 'two_wari_special',
				standard_sales_tax_included: '5,500,000',
				reduced_sales_tax_included: '',
				standard_purchases_tax_included: '',
				reduced_purchases_tax_included: '',
				simplified_sales: [],
				interim_national_tax: '10,000',
				interim_local_tax: ''
			})
		).toEqual({
			ok: true,
			input: {
				tax_year: 2025,
				method: 'two_wari_special',
				standard_sales_tax_included: 5_500_000,
				reduced_sales_tax_included: 0,
				standard_purchases_tax_included: 0,
				reduced_purchases_tax_included: 0,
				simplified_sales: [],
				interim_national_tax: 10_000,
				interim_local_tax: 0
			}
		});
	});

	it('簡易課税の区分行を変換し、不正値は行番号つきエラー', () => {
		const ok = buildConsumptionTaxRequest({
			tax_year: '2025',
			method: 'simplified',
			standard_sales_tax_included: '',
			reduced_sales_tax_included: '',
			standard_purchases_tax_included: '',
			reduced_purchases_tax_included: '',
			simplified_sales: [
				{ ...defaultSimplifiedSaleDraft(), standard_sales_tax_included: '1,100,000' }
			],
			interim_national_tax: '',
			interim_local_tax: ''
		});
		expect(ok.ok).toBe(true);
		if (ok.ok) expect(ok.input.simplified_sales[0]?.standard_sales_tax_included).toBe(1_100_000);

		const bad = buildConsumptionTaxRequest({
			tax_year: '2025',
			method: 'simplified',
			standard_sales_tax_included: '',
			reduced_sales_tax_included: '',
			standard_purchases_tax_included: '',
			reduced_purchases_tax_included: '',
			simplified_sales: [{ ...defaultSimplifiedSaleDraft(), standard_sales_tax_included: 'abc' }],
			interim_national_tax: '',
			interim_local_tax: ''
		});
		expect(bad.ok).toBe(false);
		if (!bad.ok) expect(bad.message).toContain('事業区分 1 行目');
	});
});

describe('buildResidentTaxRequest', () => {
	it('整数へ変換して組み立てる', () => {
		expect(
			buildResidentTaxRequest({
				tax_year: '2025',
				total_income: '4,000,000',
				deductions_excluding_basic: '600,000',
				human_deduction_diff: '50,000',
				income_tax_marginal_rate_percent: '10',
				furusato_donation: '50,000',
				include_per_capita_tax: true
			})
		).toEqual({
			ok: true,
			input: {
				tax_year: 2025,
				total_income: 4_000_000,
				deductions_excluding_basic: 600_000,
				human_deduction_diff: 50_000,
				income_tax_marginal_rate_percent: 10,
				furusato_donation: 50_000,
				include_per_capita_tax: true
			}
		});
	});
});

describe('buildHousingLoanCreditRequest', () => {
	it('整数へ変換して組み立てる', () => {
		expect(
			buildHousingLoanCreditRequest({
				residence_year: '2025',
				total_income: '6,000,000',
				year_end_loan_balance: '40,000,000',
				category: 'zeh_level',
				child_rearing_or_young_couple: true,
				income_tax_before_credit: '180,000',
				resident_taxable_income: '4,000,000'
			})
		).toEqual({
			ok: true,
			input: {
				residence_year: 2025,
				total_income: 6_000_000,
				year_end_loan_balance: 40_000_000,
				category: 'zeh_level',
				child_rearing_or_young_couple: true,
				income_tax_before_credit: 180_000,
				resident_taxable_income: 4_000_000
			}
		});
	});
});
