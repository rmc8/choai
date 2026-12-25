import type {
	AccountKind,
	AccountReporting,
	BlueDeduction,
	DividendTaxation,
	DividendTaxationMethod,
	ForeignTaxCarryover,
	ForeignTaxCreditRequest,
	ForeignTaxCreditResult,
	IncomeTaxRequest,
	IncomeTaxResult,
	LocalTaxResidence,
	MedicalMethod,
	SecuritiesAccount,
	SecuritiesTaxRequest,
	SecuritiesTaxResult,
	SecuritiesTaxSummary,
	SourceRef
} from '#lib/api/types';
import { get, writable } from 'svelte/store';
import { parseAmount } from '#lib/format';
import { parseAmounts, type BuildResult } from '#lib/amounts';

export const TAX_TABS = [
	'income',
	'foreign',
	'securities',
	'consumption',
	'resident',
	'housing'
] as const;

export type TaxTab = (typeof TAX_TABS)[number];

export function isTaxTab(value: string | null | undefined): value is TaxTab {
	return TAX_TABS.some((tab) => tab === value);
}

export const DEFAULT_TAX_YEAR = 2025;

export const BLUE_DEDUCTION_OPTIONS: readonly { value: BlueDeduction; label: string }[] = [
	{ value: 'none', label: 'なし（白色申告）' },
	{ value: 'ten_man', label: '10 万円' },
	{ value: 'fifty_five_man', label: '55 万円' },
	{ value: 'sixty_five_man', label: '65 万円' }
];

export const MEDICAL_METHOD_OPTIONS: readonly { value: MedicalMethod; label: string }[] = [
	{ value: 'auto', label: '自動' },
	{ value: 'normal', label: '通常の医療費控除' },
	{ value: 'self_medication', label: 'セルフメディケーション税制' }
];

export const LOCAL_TAX_RESIDENCE_OPTIONS: readonly { value: LocalTaxResidence; label: string }[] = [
	{ value: 'non_designated_city', label: '指定都市以外' },
	{ value: 'designated_city', label: '指定都市' },
	{ value: 'overseas_on_next_january_first', label: '翌年 1 月 1 日に国外' }
];

export const ACCOUNT_REPORTING_OPTIONS: readonly { value: AccountReporting; label: string }[] = [
	{ value: 'report', label: '申告する' },
	{ value: 'omit', label: '申告しない' }
];

export const DIVIDEND_TAXATION_OPTIONS: readonly { value: DividendTaxation; label: string }[] = [
	{ value: 'separate', label: '申告分離課税' },
	{ value: 'omit', label: '申告不要' }
];

export const DIVIDEND_METHOD_OPTIONS: readonly { value: DividendTaxationMethod; label: string }[] = [
	{ value: 'separate', label: '申告分離課税' },
	{ value: 'general', label: '総合課税' }
];

export interface IncomeDraft {
	tax_year: string;
	salary_revenue: string;
	income_adjustment_eligible: boolean;
	business_revenue: string;
	business_expenses: string;
	blue_deduction: BlueDeduction;
	misc_income: string;
	social_insurance: string;
	small_business_mutual_aid: string;
	life_insurance: {
		general_new: string;
		general_old: string;
		medical_care: string;
		pension_new: string;
		pension_old: string;
	};
	dependent_under_23: boolean;
	earthquake_insurance: string;
	old_long_term_insurance: string;
	medical: {
		expenses: string;
		reimbursed: string;
		self_medication_expenses: string;
		self_medication_eligible: boolean;
		method: MedicalMethod;
	};
	donations: string;
	other_deductions: string;
	withholding_tax: string;
}

export interface CarryoverDraft {
	year: string;
	excess: string;
	income_margin: string;
	prefectural_margin: string;
	municipal_margin: string;
}

export interface ForeignCreditDraft {
	tax_year: string;
	income_tax_before_credit: string;
	reconstruction_tax_before_credit: string;
	total_income_amount: string;
	foreign_income: string;
	foreign_tax_paid: string;
	local_tax_residence: LocalTaxResidence;
	carryovers: CarryoverDraft[];
}

export type { BuildResult } from '#lib/amounts';

export function defaultIncomeDraft(taxYear: number = DEFAULT_TAX_YEAR): IncomeDraft {
	return {
		tax_year: String(taxYear),
		salary_revenue: '',
		income_adjustment_eligible: false,
		business_revenue: '',
		business_expenses: '',
		blue_deduction: 'none',
		misc_income: '',
		social_insurance: '',
		small_business_mutual_aid: '',
		life_insurance: {
			general_new: '',
			general_old: '',
			medical_care: '',
			pension_new: '',
			pension_old: ''
		},
		dependent_under_23: false,
		earthquake_insurance: '',
		old_long_term_insurance: '',
		medical: {
			expenses: '',
			reimbursed: '',
			self_medication_expenses: '',
			self_medication_eligible: false,
			method: 'auto'
		},
		donations: '',
		other_deductions: '',
		withholding_tax: ''
	};
}

export function defaultCarryoverDraft(): CarryoverDraft {
	return { year: '', excess: '', income_margin: '', prefectural_margin: '', municipal_margin: '' };
}

export interface AccountTaxDraft {
	account_id: number;
	reporting: AccountReporting;
	dividend_taxation: DividendTaxation;
}

export interface SecuritiesDraft {
	tax_year: string;
	accounts: AccountTaxDraft[];
	dividend_method: DividendTaxationMethod;
}

export function defaultSecuritiesDraft(
	taxYear: number = DEFAULT_TAX_YEAR,
	accounts: readonly SecuritiesAccount[] = []
): SecuritiesDraft {
	return {
		tax_year: String(taxYear),
		accounts: accounts.map((account) => ({
			account_id: account.id,
			reporting: 'report',
			dividend_taxation: 'separate'
		})),
		dividend_method: 'separate'
	};
}

export function defaultForeignCreditDraft(
	taxYear: number = DEFAULT_TAX_YEAR
): ForeignCreditDraft {
	return {
		tax_year: String(taxYear),
		income_tax_before_credit: '',
		reconstruction_tax_before_credit: '',
		total_income_amount: '',
		foreign_income: '',
		foreign_tax_paid: '',
		local_tax_residence: 'non_designated_city',
		carryovers: []
	};
}

const INCOME_AMOUNT_LABELS = {
	salary_revenue: '給与収入',
	business_revenue: '事業収入',
	business_expenses: '事業の必要経費',
	misc_income: 'その他の雑所得',
	social_insurance: '社会保険料',
	small_business_mutual_aid: '小規模企業共済等掛金',
	earthquake_insurance: '地震保険料',
	old_long_term_insurance: '旧長期損害保険料',
	donations: '寄附金',
	other_deductions: 'その他の所得控除',
	withholding_tax: '源泉徴収税額'
} as const;

const LIFE_INSURANCE_LABELS = {
	general_new: '生命保険料（新契約・一般）',
	general_old: '生命保険料（旧契約・一般）',
	medical_care: '介護医療保険料',
	pension_new: '個人年金保険料（新契約）',
	pension_old: '個人年金保険料（旧契約）'
} as const;

const MEDICAL_LABELS = {
	expenses: '医療費',
	reimbursed: '保険金等の補てん額',
	self_medication_expenses: 'セルフメディケーション対象の購入費'
} as const;

const FOREIGN_CREDIT_EXTRA_LABELS = {
	rsu_foreign_income: 'RSU の国外源泉給与所得',
	rsu_foreign_tax_paid: 'RSU の外国源泉税（国外部分）'
} as const;

const FOREIGN_AMOUNT_LABELS = {
	income_tax_before_credit: '所得税の額',
	reconstruction_tax_before_credit: '復興特別所得税の額',
	total_income_amount: '所得総額',
	foreign_income: '国外所得金額',
	foreign_tax_paid: '控除対象外国所得税額'
} as const;

const CARRYOVER_AMOUNT_LABELS = {
	excess: '控除限度超過額',
	income_margin: '所得税の控除余裕額',
	prefectural_margin: '道府県民税の控除余裕額',
	municipal_margin: '市町村民税の控除余裕額'
} as const;

export interface IncomeSecuritiesExtras {
	securities: SecuritiesTaxSummary;
	foreignTax: {
		rsu_foreign_income: string;
		rsu_foreign_tax_paid: string;
		local_tax_residence: LocalTaxResidence;
	};
	foreignTaxCarryovers: ForeignTaxCarryover[];
}

/** フォームの入力文字列を `/v1/tax/income` のペイロードに変換する（業務検証はサーバー）。 */
export function buildIncomeTaxRequest(
	draft: IncomeDraft,
	extras?: IncomeSecuritiesExtras
): BuildResult<IncomeTaxRequest> {
	const year = parseAmount(draft.tax_year);
	if (year === null) return { ok: false, message: '年分を整数で入力してください' };
	const amounts = parseAmounts(INCOME_AMOUNT_LABELS, draft);
	if (!amounts.ok) return amounts;
	const life = parseAmounts(LIFE_INSURANCE_LABELS, draft.life_insurance);
	if (!life.ok) return life;
	const medical = parseAmounts(MEDICAL_LABELS, draft.medical);
	if (!medical.ok) return medical;
	const foreignTax = extras === undefined ? null : parseAmounts(FOREIGN_CREDIT_EXTRA_LABELS, extras.foreignTax);
	if (foreignTax !== null && !foreignTax.ok) return foreignTax;
	return {
		ok: true,
		input: {
			tax_year: year,
			salary_revenue: amounts.values.salary_revenue,
			income_adjustment_eligible: draft.income_adjustment_eligible,
			business_revenue: amounts.values.business_revenue,
			business_expenses: amounts.values.business_expenses,
			blue_deduction: draft.blue_deduction,
			misc_income: amounts.values.misc_income,
			social_insurance: amounts.values.social_insurance,
			small_business_mutual_aid: amounts.values.small_business_mutual_aid,
			life_insurance: life.values,
			dependent_under_23: draft.dependent_under_23,
			earthquake_insurance: amounts.values.earthquake_insurance,
			old_long_term_insurance: amounts.values.old_long_term_insurance,
			medical: {
				...medical.values,
				self_medication_eligible: draft.medical.self_medication_eligible,
				method: draft.medical.method
			},
			donations: amounts.values.donations,
			other_deductions: amounts.values.other_deductions,
			withholding_tax: amounts.values.withholding_tax,
			...(extras === undefined || foreignTax === null
				? {}
				: {
						securities: extras.securities,
						foreign_tax_credit: {
							rsu_foreign_income: foreignTax.values.rsu_foreign_income,
							rsu_foreign_tax_paid: foreignTax.values.rsu_foreign_tax_paid,
							local_tax_residence: extras.foreignTax.local_tax_residence
						},
						foreign_tax_carryovers: extras.foreignTaxCarryovers
					})
		}
	};
}

/** 画面の入力文字列を `/v1/tax/securities` のペイロードに変換する（業務検証はサーバー）。 */
export function buildSecuritiesTaxRequest(draft: SecuritiesDraft): BuildResult<SecuritiesTaxRequest> {
	const year = parseAmount(draft.tax_year);
	if (year === null) return { ok: false, message: '年分を整数で入力してください' };
	return {
		ok: true,
		input: {
			tax_year: year,
			reporting: draft.accounts.map((account) => ({
				account_id: account.account_id,
				reporting: account.reporting
			})),
			dividend_taxation: draft.accounts.map((account) => ({
				account_id: account.account_id,
				taxation: account.dividend_taxation
			})),
			dividend_method: draft.dividend_method
		}
	};
}

function optionLabel<T extends string>(
	options: readonly { value: T; label: string }[],
	value: T
): string {
	return options.find((item) => item.value === value)?.label ?? value;
}

export function formatAccountReporting(value: AccountReporting): string {
	return optionLabel(ACCOUNT_REPORTING_OPTIONS, value);
}

export function formatDividendTaxation(value: DividendTaxation): string {
	return optionLabel(DIVIDEND_TAXATION_OPTIONS, value);
}

export function formatDividendMethod(value: DividendTaxationMethod): string {
	return optionLabel(DIVIDEND_METHOD_OPTIONS, value);
}

/** 明細行の配当・利子の課税方法ラベル（NISA は非課税、申告対象外は申告不要）。 */
export function dividendRowLabel(
	row: { reported: boolean; general: boolean },
	accountKind: AccountKind | undefined
): string {
	if (accountKind === 'nisa') return 'NISA（非課税）';
	if (!row.reported) return '申告不要';
	return row.general ? '総合課税' : '申告分離課税';
}

/** 証券タブの結果から所得税タブへ引き継ぐ情報（プロセス内のみ・リロードで消える）。 */
export interface SecuritiesTaxHandoff {
	summary: SecuritiesTaxSummary;
	request: SecuritiesTaxRequest;
}

export const securitiesTaxHandoff = writable<SecuritiesTaxHandoff | null>(null);

export function setSecuritiesTaxHandoff(
	summary: SecuritiesTaxSummary,
	request: SecuritiesTaxRequest
): void {
	securitiesTaxHandoff.set({ summary, request });
}

export function getSecuritiesTaxHandoff(): SecuritiesTaxHandoff | null {
	return get(securitiesTaxHandoff);
}

export function clearSecuritiesTaxHandoff(): void {
	securitiesTaxHandoff.set(null);
}

export function securitiesTaxEvidence(result: SecuritiesTaxResult): TaxEvidence {
	return mergeEvidence(
		{ sources: result.sources, assumptions: result.assumptions, disclaimer: result.disclaimer },
		{
			sources: result.disposal.sources,
			assumptions: result.disposal.assumptions,
			disclaimer: result.disposal.disclaimer
		}
	);
}

/** フォームの入力文字列を `/v1/tax/foreign-credit` のペイロードに変換する。 */
export function buildForeignTaxCreditRequest(
	draft: ForeignCreditDraft
): BuildResult<ForeignTaxCreditRequest> {
	const year = parseAmount(draft.tax_year);
	if (year === null) return { ok: false, message: '年分を整数で入力してください' };
	const amounts = parseAmounts(FOREIGN_AMOUNT_LABELS, draft);
	if (!amounts.ok) return amounts;
	const carryovers: ForeignTaxCarryover[] = [];
	for (const [index, row] of draft.carryovers.entries()) {
		const carryoverYear = parseAmount(row.year);
		if (carryoverYear === null) {
			return { ok: false, message: `繰越 ${index + 1} 行目の年を整数で入力してください` };
		}
		const parsed = parseAmounts(CARRYOVER_AMOUNT_LABELS, row);
		if (!parsed.ok) {
			return { ok: false, message: `繰越 ${index + 1} 行目の${parsed.message}` };
		}
		carryovers.push({ year: carryoverYear, ...parsed.values });
	}
	return {
		ok: true,
		input: {
			tax_year: year,
			...amounts.values,
			local_tax_residence: draft.local_tax_residence,
			carryovers
		}
	};
}

/** 外国税額控除の結果に非 0 の項目または繰越が 1 つでもあるか。 */
export function hasForeignCredit(credit: ForeignTaxCreditResult | null | undefined): boolean {
	if (credit === null || credit === undefined) return false;
	return (
		credit.adjusted_foreign_income !== 0 ||
		credit.income_tax_limit !== 0 ||
		credit.reconstruction_tax_limit !== 0 ||
		credit.prefectural_tax_limit !== 0 ||
		credit.municipal_tax_limit !== 0 ||
		credit.local_tax_limit !== 0 ||
		credit.income_tax_credit !== 0 ||
		credit.reconstruction_tax_credit !== 0 ||
		credit.prefectural_tax_credit !== 0 ||
		credit.municipal_tax_credit !== 0 ||
		credit.carried_income_tax_credit !== 0 ||
		credit.carried_prefectural_tax_credit !== 0 ||
		credit.carried_municipal_tax_credit !== 0 ||
		credit.excess_current_year !== 0 ||
		credit.income_margin_current_year !== 0 ||
		credit.prefectural_margin_current_year !== 0 ||
		credit.municipal_margin_current_year !== 0 ||
		credit.carryover_used.length > 0 ||
		credit.carryover_out.length > 0
	);
}

export interface TaxEvidence {
	sources: SourceRef[];
	assumptions: string[];
	disclaimer: string;
}

/** 出典・前提・免責を重複を除いてまとめる。 */
export function mergeEvidence(...parts: TaxEvidence[]): TaxEvidence {
	const sources: SourceRef[] = [];
	const seenSources = new Set<string>();
	for (const part of parts) {
		for (const source of part.sources) {
			const key = `${source.law}\n${source.url}`;
			if (seenSources.has(key)) continue;
			seenSources.add(key);
			sources.push(source);
		}
	}
	const assumptions: string[] = [];
	for (const part of parts) {
		for (const item of part.assumptions) {
			if (!assumptions.includes(item)) assumptions.push(item);
		}
	}
	const disclaimers: string[] = [];
	for (const part of parts) {
		const text = part.disclaimer.trim();
		if (text !== '' && !disclaimers.includes(text)) disclaimers.push(text);
	}
	return { sources, assumptions, disclaimer: disclaimers.join('\n\n') };
}

/** 所得税結果の根拠（外国税額控除分があれば併記）。 */
export function incomeEvidence(result: IncomeTaxResult): TaxEvidence {
	const credit = result.foreign_tax_credit;
	return mergeEvidence(
		{ sources: result.sources, assumptions: result.assumptions, disclaimer: result.disclaimer },
		{ sources: credit.sources, assumptions: credit.assumptions, disclaimer: credit.disclaimer }
	);
}
