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
	/** 証券の計算結果から作る接続サマリー（引き継ぎ時のみ送る）。 */
	securities?: SecuritiesTaxSummary;
	/** 外国税額控除の追加入力（`securities` 指定時のみ送る）。 */
	foreign_tax_credit?: ForeignTaxCreditExtra;
	/** 外国税額控除の繰越（`securities` 指定時のみ送る）。 */
	foreign_tax_carryovers?: ForeignTaxCarryover[];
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

// ---- 証券台帳（/v1/securities） ----

export type AccountKind =
	| 'general'
	| 'specified_withholding'
	| 'specified_no_withholding'
	| 'nisa';

export type InstrumentKind =
	| 'listed_stock'
	| 'foreign_listed_stock'
	| 'mutual_fund'
	| 'mmf';

export type Currency = 'JPY' | 'USD';

export type TransactionKind = 'buy' | 'sell' | 'redemption';

export type IncomeKind = 'dividend' | 'fund_distribution' | 'special_return' | 'interest';

export type RateKind = 'ttm' | 'tts' | 'ttb';

export type FxRounding = 'floor' | 'ceil';

export interface FxConversion {
	rate_date: string;
	kind: RateKind;
	source: string;
	numerator: number;
	denominator: number;
	rounding: FxRounding;
}

export interface SecuritiesAccount {
	id: number;
	name: string;
	broker: string;
	kind: AccountKind;
}

export interface SecuritiesInstrument {
	id: number;
	symbol: string;
	name: string;
	kind: InstrumentKind;
	currency: Currency;
}

export interface SecuritiesTransaction {
	id: number;
	account_id: number;
	instrument_id: number;
	kind: TransactionKind;
	trade_date: string;
	contract_date: string | null;
	quantity: number;
	price: number | null;
	gross_amount: number;
	fee: number;
	fx: FxConversion | null;
	yen_gross_amount: number;
	yen_fee: number;
	withholding_tax: number;
	memo: string | null;
}

export interface SecuritiesIncome {
	id: number;
	account_id: number;
	instrument_id: number;
	kind: IncomeKind;
	paid_on: string;
	gross_amount: number;
	foreign_tax: number;
	fx: FxConversion | null;
	yen_gross_amount: number;
	yen_foreign_tax: number;
	withholding_tax: number;
	memo: string | null;
}

export interface RsuVest {
	id: number;
	account_id: number;
	instrument_id: number;
	vested_on: string;
	shares: number;
	fair_value: number | null;
	gross_amount: number;
	fx: FxConversion | null;
	cost_fx: FxConversion | null;
	yen_amount: number;
	yen_cost_amount: number;
	foreign_tax: number;
	yen_foreign_tax: number;
	memo: string | null;
}

export interface CarryoverLoss {
	year: number;
	amount: number;
}

export interface NewSecuritiesAccount {
	name: string;
	broker: string;
	kind: AccountKind;
}

export interface NewSecuritiesInstrument {
	symbol: string;
	name: string;
	kind: InstrumentKind;
	currency: Currency;
}

export interface NewSecuritiesTransaction {
	account_id: number;
	instrument_id: number;
	kind: TransactionKind;
	trade_date: string;
	quantity: number;
	price?: number;
	gross_amount: number;
	fee: number;
	contract_date?: string;
	fx?: FxConversion;
	withholding_tax: number;
	memo?: string;
}

export interface NewSecuritiesIncome {
	account_id: number;
	instrument_id: number;
	kind: IncomeKind;
	paid_on: string;
	gross_amount: number;
	foreign_tax: number;
	fx?: FxConversion;
	withholding_tax: number;
	memo?: string;
}

export interface NewRsuVest {
	account_id: number;
	instrument_id: number;
	vested_on: string;
	shares: number;
	fair_value?: number;
	gross_amount: number;
	fx?: FxConversion;
	cost_fx?: FxConversion;
	foreign_tax: number;
	memo?: string;
}

export interface LossCarryoverInput {
	amount: number;
}

export interface ForeignTaxCarryoverInput {
	excess: number;
	income_margin: number;
	prefectural_margin: number;
	municipal_margin: number;
}

// ---- 証券税計算（/v1/tax/securities） ----

export type AccountReporting = 'report' | 'omit';

export type DividendTaxation = 'separate' | 'omit';

export type DividendTaxationMethod = 'separate' | 'general';

export interface AccountReportingEntry {
	account_id: number;
	reporting: AccountReporting;
}

export interface DividendTaxationEntry {
	account_id: number;
	taxation: DividendTaxation;
}

export interface SecuritiesTaxRequest {
	tax_year: number;
	reporting: AccountReportingEntry[];
	dividend_taxation: DividendTaxationEntry[];
	dividend_method: DividendTaxationMethod;
}

export interface DisposalGroup {
	account_id: number | null;
	instrument_id: number;
	kind: InstrumentKind;
	reporting: AccountReporting;
	reported: boolean;
	proceeds: number;
	acquisition_cost: number;
	transfer_fees: number;
	gain: number;
	withholding_tax: number;
	remaining_quantity: number;
	acquisition_cost_remaining: number;
}

export interface DisposalTaxResult {
	tax_year: number;
	groups: DisposalGroup[];
	listed_gain: number;
	general_gain: number;
	reported_withholding_tax: number;
	rsu_salary_revenue: number;
	assumptions: string[];
	sources: SourceRef[];
	disclaimer: string;
}

export interface DividendGroup {
	account_id: number;
	instrument_id: number;
	kind: IncomeKind;
	taxation: DividendTaxation;
	reported: boolean;
	general: boolean;
	gross_amount: number;
	withholding_tax: number;
	foreign_tax: number;
}

export interface DividendBreakdown {
	groups: DividendGroup[];
	separate_dividend_income: number;
	separate_interest_income: number;
	omitted_income: number;
	nisa_income: number;
	special_returns: number;
	withholding_tax: number;
	foreign_tax: number;
	general_stock_dividends: number;
	general_fund_distributions: number;
	general_foreign_dividends: number;
	general_dividend_income: number;
}

export interface SecuritiesCarryoverUsed {
	year: number;
	amount: number;
}

/** 証券の計算結果から作る所得税への接続サマリー。 */
export interface SecuritiesTaxSummary {
	tax_year: number;
	rsu_salary_revenue: number;
	general_dividends: GeneralDividendIncome;
	separate_listed_gain_before: number;
	separate_listed_gain_after: number;
	separate_dividend_before: number;
	separate_dividend_after: number;
	separate_interest_before: number;
	separate_interest_after: number;
	reported_withholding_tax: number;
	foreign_tax_paid: number;
	foreign_source_income: number;
}

/** 外国税額控除の追加入力（証券から自動算定できない部分）。 */
export interface ForeignTaxCreditExtra {
	rsu_foreign_income: number;
	rsu_foreign_tax_paid: number;
	local_tax_residence: LocalTaxResidence;
}

/** 証券税計算の結果（`ListedSecuritiesTaxResult` に接続サマリーを添えたもの）。 */
export interface SecuritiesTaxResult {
	tax_year: number;
	disposal: DisposalTaxResult;
	dividends: DividendBreakdown;
	disposal_loss_used_against_dividends: number;
	carryover_used: SecuritiesCarryoverUsed[];
	carryover_out: CarryoverLoss[];
	listed_gain_after_offset: number;
	dividend_income_after_offset: number;
	listed_gain_after: number;
	dividend_income_after: number;
	interest_income_after: number;
	carryover_used_on_listed_gain: number;
	carryover_used_on_dividends: number;
	taxable_base: number;
	income_tax: number;
	reconstruction_tax: number;
	total_tax: number;
	foreign_source_income: number;
	withholding_tax: number;
	filing_tax: number;
	assumptions: string[];
	sources: SourceRef[];
	disclaimer: string;
	securities_summary: SecuritiesTaxSummary;
}

// ---- 為替レート（/v1/fx） ----

export type RateOrigin = 'bank_public' | 'official' | 'manual' | 'csv';

export interface FxRate {
	rate_date: string;
	base: Currency;
	quote: Currency;
	kind: RateKind;
	numerator: number;
	denominator: number;
	source: string;
	origin: RateOrigin;
	acquired_on: string;
	verified_on: string | null;
}

export interface NewFxRate {
	rate_date: string;
	base: Currency;
	quote: Currency;
	kind: RateKind;
	numerator: number;
	denominator: number;
	source: string;
	origin: RateOrigin;
	acquired_on: string;
	verified_on?: string;
}

export interface RateLookup {
	rate: FxRate;
	requested_date: string;
	used_date: string;
	shifted: boolean;
}

export interface ConvertFxRequest {
	amount_minor: number;
	currency: 'USD';
	date: string;
	kind: RateKind;
	source: string;
	rounding: FxRounding;
}

export interface ConvertFxResult {
	lookup: RateLookup;
	yen: number;
}

export interface ImportFxRatesCsvRequest {
	csv: string;
	source: string;
	origin?: RateOrigin;
	acquired_on: string;
	verified_on?: string;
}

export interface FxImportSummary {
	inserted: number;
	unchanged: number;
}

// ---- 申告書欄マッピング（/v1/filing/mapping） ----

export type FilingForm = 'first' | 'third' | 'listed_loss_supplementary';

export interface FilingField {
	form: FilingForm;
	field: string;
	label: string;
	amount: number;
}

export interface FilingMapping {
	tax_year: number;
	fields: FilingField[];
	requires_supplementary: boolean;
	attachments: string[];
	notes: string[];
	sources: SourceRef[];
	disclaimer: string;
}

export interface FilingMappingRequest {
	income: IncomeTaxRequest;
	securities: SecuritiesTaxRequest | null;
}

// ---- CSV 取込（/v1/import） ----

export type SourceKind = 'bank_csv' | 'card_csv';

export type CsvEncoding = 'utf8' | 'shift_jis';

export type ColumnRef = string | number;

export type AmountLayout =
	| { layout: 'signed'; column: ColumnRef }
	| { layout: 'withdrawal_deposit'; withdrawal: ColumnRef; deposit: ColumnRef };

export interface CsvImportProfile {
	source: string;
	kind: SourceKind;
	base_account: string;
	base_side_for_positive: Side;
	positive_counter_account: string;
	negative_counter_account: string;
	positive_tax_category: TaxCategory;
	negative_tax_category: TaxCategory;
	date_column: ColumnRef;
	amount: AmountLayout;
	description_column: ColumnRef;
	counterparty_column: ColumnRef | null;
	header_rows: number;
	footer_rows: number;
}

export interface ImportCsvRequest {
	profile: CsvImportProfile;
	file_name?: string;
	content_base64: string;
}

export interface ImportSummary {
	new: number;
	duplicate_existing: number;
	duplicate_in_file: number;
	invalid: number;
}

export type ImportCandidateStatus =
	| { kind: 'new' }
	| { kind: 'duplicate_existing'; journal_id: number }
	| { kind: 'duplicate_in_file' }
	| { kind: 'invalid'; message: string };

export interface PendingJournal {
	date: string;
	description: string;
	counterparty: string | null;
	source: string;
	lines: JournalLine[];
}

export interface ImportCandidate {
	row_number: number;
	date: string | null;
	amount: number | null;
	description: string | null;
	counterparty: string | null;
	content_hash: string | null;
	journal: PendingJournal | null;
	status: ImportCandidateStatus;
}

export interface ImportPreview {
	source: string;
	kind: SourceKind;
	file_name: string | null;
	file_sha256: string;
	encoding: CsvEncoding;
	rows_total: number;
	summary: ImportSummary;
	candidates: ImportCandidate[];
}

export interface ImportApplyResult {
	import_id: number;
	preview: ImportPreview;
	journal_ids: number[];
	rows_imported: number;
	rows_duplicate: number;
}

export interface ImportSource {
	id: number;
	source: string;
	kind: SourceKind;
	file_name: string | null;
	file_sha256: string;
	imported_at: string;
	rows_total: number;
	rows_imported: number;
	rows_duplicate: number;
}

export interface ImportRowError {
	row_number: number;
	message: string;
}

// ---- バックアップ（/v1/backup） ----

export interface BackupCreated {
	path: string;
}

// ---- 固定資産台帳・減価償却（/v1/assets・/v1/depreciation） ----

export type AssetClass =
	| 'building'
	| 'building_equipment'
	| 'structure'
	| 'machinery'
	| 'tools_fixtures'
	| 'vehicles'
	| 'intangible'
	| 'other';

export type DepreciationMethod = 'straight_line' | 'declining_balance';

export type ExpensePolicy = 'depreciable' | 'immediate_expense' | 'small_business_special';

export interface NewFixedAsset {
	name: string;
	class: AssetClass;
	acquisition_date: string;
	service_start_date: string;
	acquisition_cost: number;
	useful_life_years?: number;
	method?: DepreciationMethod;
	policy: ExpensePolicy;
	is_short_life: boolean;
	is_for_leasing: boolean;
	asset_account_code: string;
	accumulated_depreciation_account_code?: string;
	depreciation_expense_account_code: string;
}

export interface FixedAsset {
	id: number;
	name: string;
	class: AssetClass;
	acquisition_date: string;
	service_start_date: string;
	acquisition_cost: number;
	useful_life_years: number | null;
	method: DepreciationMethod | null;
	policy: ExpensePolicy;
	is_short_life: boolean;
	is_for_leasing: boolean;
	asset_account_code: string;
	accumulated_depreciation_account_code: string | null;
	depreciation_expense_account_code: string;
}

export interface DepreciationEntry {
	asset_id: number;
	fiscal_year: number;
	opening_book_value: number;
	depreciation: number;
	closing_book_value: number;
	months_used: number;
	method_applied: DepreciationMethod | null;
	switched_to_revised: boolean;
	policy: ExpensePolicy;
}

export interface DepreciationPost {
	entry: DepreciationEntry;
	journal_id: number | null;
}

export interface PostedDepreciation {
	asset_id: number;
	fiscal_year: number;
	journal_id: number;
	depreciation: number;
}

export interface DepreciationPostSummary {
	posted: PostedDepreciation[];
	skipped: number;
	total_depreciation: number;
}

// ---- 消費税・住民税・ふるさと納税（/v1/tax） ----

export type ConsumptionMethod = 'two_wari_special' | 'simplified' | 'standard';

export type SimplifiedBusinessClass =
	| 'class1'
	| 'class2'
	| 'class3'
	| 'class4'
	| 'class5'
	| 'class6';

export interface SimplifiedSaleInput {
	class: SimplifiedBusinessClass;
	standard_sales_tax_included: number;
	reduced_sales_tax_included: number;
}

export interface ConsumptionTaxRequest {
	tax_year: number;
	method: ConsumptionMethod;
	standard_sales_tax_included: number;
	reduced_sales_tax_included: number;
	standard_purchases_tax_included: number;
	reduced_purchases_tax_included: number;
	simplified_sales: SimplifiedSaleInput[];
	interim_national_tax: number;
	interim_local_tax: number;
}

export interface ConsumptionTaxResult {
	tax_year: number;
	method: ConsumptionMethod;
	standard_taxable_base: number;
	reduced_taxable_base: number;
	output_national_tax: number;
	input_credit_national_tax: number;
	national_tax_due: number;
	local_tax_due: number;
	interim_national_tax: number;
	interim_local_tax: number;
	filing_national_tax: number;
	filing_local_tax: number;
	total_filing_tax: number;
	sources: SourceRef[];
	assumptions: string[];
	disclaimer: string;
}

export interface ResidentTaxRequest {
	tax_year: number;
	total_income: number;
	deductions_excluding_basic: number;
	human_deduction_diff: number;
	income_tax_marginal_rate_percent: number;
	furusato_donation: number;
	include_per_capita_tax: boolean;
}

export interface FurusatoDeductionBreakdown {
	donation: number;
	income_tax_deduction: number;
	resident_basic_credit: number;
	resident_special_credit_raw: number;
	resident_special_credit_limit: number;
	resident_special_credit: number;
	total_credit: number;
	net_self_burden: number;
}

export interface ResidentTaxResult {
	tax_year: number;
	basic_deduction: number;
	taxable_income: number;
	income_levy_before_credits: number;
	adjustment_credit: number;
	income_levy_before_furusato: number;
	furusato: FurusatoDeductionBreakdown;
	income_levy: number;
	per_capita_tax: number;
	forest_environment_tax: number;
	total_tax: number;
	sources: SourceRef[];
	assumptions: string[];
	disclaimer: string;
}

export interface FurusatoLimitResult {
	tax_year: number;
	estimated_limit: number;
	income_levy_before_furusato: number;
	resident_special_credit_limit: number;
	income_tax_marginal_rate_percent: number;
	sources: SourceRef[];
	assumptions: string[];
	disclaimer: string;
}

export type HousingCategory =
	| 'long_term_quality_or_low_carbon'
	| 'zeh_level'
	| 'energy_saving_standard'
	| 'other';

export interface HousingLoanCreditRequest {
	residence_year: number;
	total_income: number;
	year_end_loan_balance: number;
	category: HousingCategory;
	child_rearing_or_young_couple: boolean;
	income_tax_before_credit: number;
	resident_taxable_income: number;
}

export interface HousingLoanCreditResult {
	residence_year: number;
	eligible: boolean;
	loan_limit: number;
	applicable_balance: number;
	credit_before_tax_cap: number;
	income_tax_credit: number;
	unused_credit: number;
	estimated_resident_tax_credit: number;
	sources: SourceRef[];
	assumptions: string[];
	disclaimer: string;
}

export interface ApiKeyInfo {
	id: number;
	name: string;
	key_prefix: string;
	last_used_at: string | null;
	revoked_at: string | null;
	created_at: string;
}

export interface CreatedApiKey {
	api_key: ApiKeyInfo;
	plaintext_key: string;
}

export interface ServerInfo {
	mcp_http: boolean;
}
