import {
	getBalanceSheet,
	getGeneralLedger,
	getJournalBook,
	getProfitAndLoss,
	getTrialBalance,
	listAccounts,
	listFiscalYears
} from '#lib/api/ledger';
import type { PageLoad } from './$types';

const TABS = ['trial', 'pl', 'bs', 'gl', 'book'] as const;
type Tab = (typeof TABS)[number];

function isTab(value: string): value is Tab {
	return (TABS as readonly string[]).includes(value);
}

export const load: PageLoad = async ({ url }) => {
	const [fiscalYears, accounts] = await Promise.all([listFiscalYears(), listAccounts()]);
	const years = [...fiscalYears].sort((left, right) => right.year - left.year);
	const requested = Number(url.searchParams.get('year') ?? '');
	const selected = years.find((item) => item.year === requested) ?? years[0] ?? null;
	const tabParam = url.searchParams.get('tab') ?? 'trial';
	const tab: Tab = isTab(tabParam) ? tabParam : 'trial';

	if (selected === null) {
		return {
			years,
			accounts,
			selectedYear: null,
			tab,
			trialBalance: null,
			profitAndLoss: null,
			balanceSheet: null,
			journalBook: null,
			selectedAccount: null,
			generalLedger: null
		};
	}

	const accountParam = url.searchParams.get('account') ?? '';
	const selectedAccount = accounts.some((account) => account.code === accountParam)
		? accountParam
		: null;

	const [trialBalance, profitAndLoss, balanceSheet, journalBook, generalLedger] =
		await Promise.all([
			getTrialBalance(selected.year),
			getProfitAndLoss(selected.year),
			getBalanceSheet(selected.year),
			getJournalBook(selected.year),
			selectedAccount === null ? Promise.resolve(null) : getGeneralLedger(selected.year, selectedAccount)
		]);

	return {
		years,
		accounts,
		selectedYear: selected.year,
		tab,
		trialBalance,
		profitAndLoss,
		balanceSheet,
		journalBook,
		selectedAccount,
		generalLedger
	};
};
