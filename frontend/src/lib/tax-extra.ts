import type {
	ConsumptionMethod,
	ConsumptionTaxRequest,
	HousingCategory,
	HousingLoanCreditRequest,
	ResidentTaxRequest,
	SimplifiedBusinessClass,
	SimplifiedSaleInput
} from '#lib/api/types';
import { parseAmounts, parseIntegerField, type BuildResult } from '#lib/amounts';

export const CONSUMPTION_METHOD_OPTIONS: readonly { value: ConsumptionMethod; label: string }[] = [
	{ value: 'two_wari_special', label: '2割特例' },
	{ value: 'simplified', label: '簡易課税制度' },
	{ value: 'standard', label: '本則課税（割戻し計算）' }
];

export const SIMPLIFIED_CLASS_OPTIONS: readonly {
	value: SimplifiedBusinessClass;
	label: string;
}[] = [
	{ value: 'class1', label: '第1種（卸売業・90%）' },
	{ value: 'class2', label: '第2種（小売業等・80%）' },
	{ value: 'class3', label: '第3種（製造・建設等・70%）' },
	{ value: 'class4', label: '第4種（飲食店・その他・60%）' },
	{ value: 'class5', label: '第5種（サービス・IT等・50%）' },
	{ value: 'class6', label: '第6種（不動産業・40%）' }
];

export const MARGINAL_RATE_OPTIONS: readonly { value: string; label: string }[] = [
	{ value: '0', label: '0%' },
	{ value: '5', label: '5%' },
	{ value: '10', label: '10%' },
	{ value: '20', label: '20%' },
	{ value: '23', label: '23%' },
	{ value: '33', label: '33%' },
	{ value: '40', label: '40%' },
	{ value: '45', label: '45%' }
];

export interface SimplifiedSaleDraft {
	class: SimplifiedBusinessClass;
	standard_sales_tax_included: string;
	reduced_sales_tax_included: string;
}

export function defaultSimplifiedSaleDraft(): SimplifiedSaleDraft {
	return {
		class: 'class5',
		standard_sales_tax_included: '',
		reduced_sales_tax_included: ''
	};
}

export interface ConsumptionDraft {
	tax_year: string;
	method: ConsumptionMethod;
	standard_sales_tax_included: string;
	reduced_sales_tax_included: string;
	standard_purchases_tax_included: string;
	reduced_purchases_tax_included: string;
	simplified_sales: SimplifiedSaleDraft[];
	interim_national_tax: string;
	interim_local_tax: string;
}

const CONSUMPTION_AMOUNT_LABELS = {
	standard_sales_tax_included: '標準税率10% 税込売上',
	reduced_sales_tax_included: '軽減税率8% 税込売上',
	standard_purchases_tax_included: '標準税率10% 税込仕入',
	reduced_purchases_tax_included: '軽減税率8% 税込仕入',
	interim_national_tax: '中間納付（国税）',
	interim_local_tax: '中間納付（地方消費税）'
} as const;

const SIMPLIFIED_ROW_LABELS = {
	standard_sales_tax_included: '標準税率10% 税込売上',
	reduced_sales_tax_included: '軽減税率8% 税込売上'
} as const;

export function buildConsumptionTaxRequest(
	draft: ConsumptionDraft
): BuildResult<ConsumptionTaxRequest> {
	const year = parseIntegerField('年分', draft.tax_year);
	if (!year.ok) return year;
	const amounts = parseAmounts(CONSUMPTION_AMOUNT_LABELS, draft);
	if (!amounts.ok) return amounts;

	const simplifiedSales: SimplifiedSaleInput[] = [];
	if (draft.method === 'simplified') {
		for (const [index, row] of draft.simplified_sales.entries()) {
			const parsed = parseAmounts(SIMPLIFIED_ROW_LABELS, row);
			if (!parsed.ok) {
				return { ok: false, message: `事業区分 ${index + 1} 行目の${parsed.message}` };
			}
			simplifiedSales.push({
				class: row.class,
				...parsed.values
			});
		}
	}

	return {
		ok: true,
		input: {
			tax_year: year.value,
			method: draft.method,
			...amounts.values,
			simplified_sales: simplifiedSales
		}
	};
}

export interface ResidentDraft {
	tax_year: string;
	total_income: string;
	deductions_excluding_basic: string;
	human_deduction_diff: string;
	income_tax_marginal_rate_percent: string;
	furusato_donation: string;
	include_per_capita_tax: boolean;
}

const RESIDENT_AMOUNT_LABELS = {
	total_income: '合計所得金額',
	deductions_excluding_basic: '基礎控除以外の所得控除',
	human_deduction_diff: '人的控除差の合計',
	furusato_donation: 'ふるさと納税額'
} as const;

export function buildResidentTaxRequest(draft: ResidentDraft): BuildResult<ResidentTaxRequest> {
	const year = parseIntegerField('年分', draft.tax_year);
	if (!year.ok) return year;
	const amounts = parseAmounts(RESIDENT_AMOUNT_LABELS, draft);
	if (!amounts.ok) return amounts;
	const rate = parseIntegerField('所得税の限界税率', draft.income_tax_marginal_rate_percent);
	if (!rate.ok) return rate;

	return {
		ok: true,
		input: {
			tax_year: year.value,
			...amounts.values,
			income_tax_marginal_rate_percent: rate.value,
			include_per_capita_tax: draft.include_per_capita_tax
		}
	};
}

export const HOUSING_CATEGORY_OPTIONS: readonly { value: HousingCategory; label: string }[] = [
	{ value: 'long_term_quality_or_low_carbon', label: '長期優良・低炭素住宅' },
	{ value: 'zeh_level', label: 'ZEH水準省エネ住宅' },
	{ value: 'energy_saving_standard', label: '省エネ基準適合住宅' },
	{ value: 'other', label: 'その他の住宅' }
];

export interface HousingLoanDraft {
	residence_year: string;
	total_income: string;
	year_end_loan_balance: string;
	category: HousingCategory;
	child_rearing_or_young_couple: boolean;
	income_tax_before_credit: string;
	resident_taxable_income: string;
}

const HOUSING_AMOUNT_LABELS = {
	total_income: '合計所得金額',
	year_end_loan_balance: '年末ローン残高',
	income_tax_before_credit: '控除前の所得税額',
	resident_taxable_income: '住民税の課税総所得金額'
} as const;

export function buildHousingLoanCreditRequest(
	draft: HousingLoanDraft
): BuildResult<HousingLoanCreditRequest> {
	const year = parseIntegerField('居住開始年', draft.residence_year);
	if (!year.ok) return year;
	const amounts = parseAmounts(HOUSING_AMOUNT_LABELS, draft);
	if (!amounts.ok) return amounts;

	return {
		ok: true,
		input: {
			residence_year: year.value,
			...amounts.values,
			category: draft.category,
			child_rearing_or_young_couple: draft.child_rearing_or_young_couple
		}
	};
}
