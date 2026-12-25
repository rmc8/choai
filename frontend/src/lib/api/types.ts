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
