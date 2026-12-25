import { apiRequest, toQuery } from '#lib/api/client';
import type {
	Account,
	AccountCategory,
	AuditEntry,
	BalanceSheet,
	FiscalYear,
	FiscalYearStatus,
	GeneralLedger,
	Health,
	Journal,
	JournalBook,
	JournalInput,
	ProfitAndLoss,
	TrialBalance,
	VerificationReport
} from '#lib/api/types';

export function listFiscalYears(): Promise<FiscalYear[]> {
	return apiRequest('/fiscal-years');
}

/** 候補トークンで `/v1/fiscal-years` を叩いて検証する（保存はしない）。 */
export function verifyToken(token: string): Promise<FiscalYear[]> {
	return apiRequest('/fiscal-years', { token });
}

export function createFiscalYear(year: number): Promise<FiscalYear> {
	return apiRequest('/fiscal-years', { method: 'POST', body: { year } });
}

export function updateFiscalYear(year: number, status: FiscalYearStatus): Promise<FiscalYear> {
	return apiRequest(`/fiscal-years/${year}`, { method: 'PATCH', body: { status } });
}

export function listAccounts(): Promise<Account[]> {
	return apiRequest('/accounts');
}

export function createAccount(input: {
	code: string;
	name: string;
	category: AccountCategory;
}): Promise<Account> {
	return apiRequest('/accounts', { method: 'POST', body: input });
}

export function updateAccount(code: string, name: string): Promise<Account> {
	return apiRequest(`/accounts/${encodeURIComponent(code)}`, { method: 'PATCH', body: { name } });
}

export function deleteAccount(code: string): Promise<void> {
	return apiRequest(`/accounts/${encodeURIComponent(code)}`, { method: 'DELETE' });
}

export function listJournals(year: number): Promise<Journal[]> {
	return apiRequest(`/journals${toQuery({ fiscal_year: year })}`);
}

export function getJournal(id: number): Promise<Journal> {
	return apiRequest(`/journals/${id}`);
}

export function getJournalAudit(id: number): Promise<AuditEntry[]> {
	return apiRequest(`/journals/${id}/audit`);
}

export function createJournal(input: JournalInput): Promise<Journal> {
	return apiRequest('/journals', { method: 'POST', body: input });
}

export function updateJournal(
	id: number,
	input: JournalInput,
	reason?: string
): Promise<Journal> {
	const body = reason === undefined || reason.trim() === '' ? input : { ...input, reason };
	return apiRequest(`/journals/${id}`, { method: 'PATCH', body });
}

export function deleteJournal(id: number, reason?: string): Promise<void> {
	const query =
		reason === undefined || reason.trim() === '' ? '' : toQuery({ reason: reason.trim() });
	return apiRequest(`/journals/${id}${query}`, { method: 'DELETE' });
}

export function getTrialBalance(year: number): Promise<TrialBalance> {
	return apiRequest(`/reports/trial-balance${toQuery({ fiscal_year: year })}`);
}

export function getProfitAndLoss(year: number): Promise<ProfitAndLoss> {
	return apiRequest(`/reports/pl${toQuery({ fiscal_year: year })}`);
}

export function getBalanceSheet(year: number): Promise<BalanceSheet> {
	return apiRequest(`/reports/bs${toQuery({ fiscal_year: year })}`);
}

export function getGeneralLedger(year: number, accountCode: string): Promise<GeneralLedger> {
	return apiRequest(
		`/reports/general-ledger${toQuery({ fiscal_year: year, account_code: accountCode })}`
	);
}

export function getJournalBook(year: number): Promise<JournalBook> {
	return apiRequest(`/reports/journal-book${toQuery({ fiscal_year: year })}`);
}

export function verifyLedger(): Promise<VerificationReport> {
	return apiRequest('/verify');
}

function isHealth(value: unknown): value is Health {
	return typeof value === 'object' && value !== null && 'status' in value && typeof value.status === 'string';
}

/** `/healthz` は `/v1` の外（認証不要）。 */
export async function getHealth(): Promise<Health> {
	const response = await fetch('/healthz', { headers: { Accept: 'application/json' } });
	if (!response.ok) {
		throw new Error(`healthz が HTTP ${response.status} を返しました`);
	}
	const payload: unknown = await response.json();
	if (!isHealth(payload)) {
		throw new Error('healthz の応答が想定の形ではありません');
	}
	return payload;
}
