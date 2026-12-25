/**
 * `choai-api` の `/v1` レスポンス型（snake_case のまま）。
 * 画面が使うフィールドだけを定義する。
 */

export type FiscalYearStatus = 'open' | 'closed';

export interface FiscalYear {
	year: number;
	status: FiscalYearStatus;
}

export type AccountCategory = 'asset' | 'liability' | 'equity' | 'revenue' | 'expense';

export interface Account {
	code: string;
	name: string;
	category: AccountCategory;
}

export type Side = 'debit' | 'credit';

export type TaxCategory =
	| 'out_of_scope'
	| 'exempt'
	| 'taxable_sale_10'
	| 'taxable_sale_8'
	| 'taxable_purchase_10'
	| 'taxable_purchase_8';

export interface JournalLine {
	side: Side;
	account_code: string;
	amount: number;
	tax_category: TaxCategory;
}

export interface Journal {
	id: number;
	fiscal_year: number;
	date: string;
	description: string;
	counterparty: string | null;
	source: string;
	content_hash: string;
	lines: JournalLine[];
}

export interface JournalInput {
	date: string;
	description: string;
	counterparty: string | null;
	source: string;
	lines: JournalLine[];
}

export interface AuditEntry {
	id: number;
	journal_id: number;
	action: string;
	before: unknown;
	after: unknown;
	reason: string | null;
	created_at: string;
}

export interface TrialBalanceRow {
	account: Account;
	opening_debit: number;
	opening_credit: number;
	period_debit: number;
	period_credit: number;
	closing_debit: number;
	closing_credit: number;
}

export interface TrialBalance {
	rows: TrialBalanceRow[];
	total_debit: number;
	total_credit: number;
}

export interface AccountBalance {
	account: Account;
	amount: number;
}

export interface ProfitAndLoss {
	revenues: AccountBalance[];
	expenses: AccountBalance[];
	total_revenue: number;
	total_expense: number;
	net_income: number;
}

export interface BalanceSheet {
	assets: AccountBalance[];
	liabilities: AccountBalance[];
	equity: AccountBalance[];
	total_assets: number;
	total_liabilities: number;
	total_equity: number;
	net_income: number;
	total_liabilities_and_equity: number;
}

export interface OpeningBalance {
	fiscal_year: number;
	account_code: string;
	side: Side;
	amount: number;
}

export interface GeneralLedgerEntry {
	journal_id: number;
	date: string;
	description: string;
	counterparty: string | null;
	side: Side;
	amount: number;
	tax_category: TaxCategory;
	running_balance: number;
}

export interface GeneralLedger {
	account: Account;
	opening: OpeningBalance | null;
	entries: GeneralLedgerEntry[];
	closing_balance: number;
}

export interface JournalBook {
	journals: Journal[];
	total_debit: number;
	total_credit: number;
}

export interface VerifyIssue {
	code: string;
	subject: string;
	message: string;
}

export interface VerificationReport {
	issues: VerifyIssue[];
}

export interface Health {
	status: string;
}

// ---- 税計算（/v1/tax） ----

export type BlueDeduction = 'none' | 'ten_man' | 'fifty_five_man' | 'sixty_five_man';

export type MedicalMethod = 'auto' | 'normal' | 'self_medication';

export type LocalTaxResidence =
	| 'non_designated_city'
	| 'designated_city'
	| 'overseas_on_next_january_first';

export interface SourceRef {
	law: string;
	url: string;
	checked: string;
}

export interface LifeInsurancePaid {
	general_new: number;
	general_old: number;
	medical_care: number;
	pension_new: number;
	pension_old: number;
}

export interface MedicalExpense {
	expenses: number;
	reimbursed: number;
	self_medication_expenses: number;
	self_medication_eligible: boolean;
	method: MedicalMethod;
}

export interface IncomeTaxRequest {
	tax_year: number;
	salary_revenue: number;
	income_adjustment_eligible: boolean;
	business_revenue: number;
	business_expenses: number;
	blue_deduction: BlueDeduction;
	misc_income: number;
	social_insurance: number;
	small_business_mutual_aid: number;
	life_insurance: LifeInsurancePaid;
	dependent_under_23: boolean;
	earthquake_insurance: number;
	old_long_term_insurance: number;
	medical: MedicalExpense;
	donations: number;
	other_deductions: number;
	withholding_tax: number;
}

export interface ForeignTaxCarryover {
	year: number;
	excess: number;
	income_margin: number;
	prefectural_margin: number;
	municipal_margin: number;
}

export interface ForeignTaxCreditRequest {
	tax_year: number;
	income_tax_before_credit: number;
	reconstruction_tax_before_credit: number;
	total_income_amount: number;
	foreign_income: number;
	foreign_tax_paid: number;
	local_tax_residence: LocalTaxResidence;
	carryovers: ForeignTaxCarryover[];
}

export interface CarryoverUsed {
	year: number;
	income_tax: number;
	prefectural_tax: number;
	municipal_tax: number;
}

export interface ForeignTaxCreditResult {
	adjusted_foreign_income: number;
	income_tax_limit: number;
	reconstruction_tax_limit: number;
	prefectural_tax_limit: number;
	municipal_tax_limit: number;
	local_tax_limit: number;
	income_tax_credit: number;
	reconstruction_tax_credit: number;
	prefectural_tax_credit: number;
	municipal_tax_credit: number;
	carried_income_tax_credit: number;
	carried_prefectural_tax_credit: number;
	carried_municipal_tax_credit: number;
	excess_current_year: number;
	income_margin_current_year: number;
	prefectural_margin_current_year: number;
	municipal_margin_current_year: number;
	carryover_used: CarryoverUsed[];
	carryover_out: ForeignTaxCarryover[];
	assumptions: string[];
	sources: SourceRef[];
	disclaimer: string;
}

export interface IncomeBreakdown {
	salary_revenue: number;
	salary_income_before_adjustment: number;
	income_adjustment: number;
	salary_income: number;
	business_revenue: number;
	business_expenses: number;
	blue_deduction_applied: number;
	business_income: number;
	misc_income: number;
	total_income: number;
}

export interface DeductionBreakdown {
	basic: number;
	social_insurance: number;
	small_business_mutual_aid: number;
	life_insurance: number;
	earthquake: number;
	medical: number;
	donation: number;
	other: number;
	total: number;
}

export interface GeneralDividendIncome {
	domestic_stock: number;
	fund_distribution: number;
	foreign: number;
}

export interface IncomeTaxResult {
	tax_year: number;
	rules_label: string;
	income: IncomeBreakdown;
	deductions: DeductionBreakdown;
	taxable_income: number;
	marginal_rate_percent: number;
	base_income_tax: number;
	reconstruction_tax: number;
	total_tax: number;
	withholding_tax: number;
	filing_tax: number;
	general_dividends: GeneralDividendIncome;
	comprehensive_income_tax: number;
	separate_income_tax: number;
	dividend_credit: number;
	separate_taxable_base: number;
	foreign_tax_credit: ForeignTaxCreditResult;
	total_withholding_tax: number;
	sources: SourceRef[];
	assumptions: string[];
	disclaimer: string;
}
