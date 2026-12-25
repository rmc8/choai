import type { PageLoad } from './$types';
import {
	listForeignTaxCarryovers,
	listLossCarryovers,
	listRsuVests,
	listSecuritiesAccounts,
	listSecuritiesIncome,
	listSecuritiesInstruments,
	listSecuritiesTransactions
} from '#lib/api/securities';
import { isSecuritiesTab, type SecuritiesTab } from '#lib/securities';

export const load: PageLoad = async ({ url }) => {
	const tabParam = url.searchParams.get('tab');
	const tab: SecuritiesTab = isSecuritiesTab(tabParam) ? tabParam : 'accounts';
	const [
		accounts,
		instruments,
		transactions,
		income,
		rsuVests,
		lossCarryovers,
		foreignTaxCarryovers
	] = await Promise.all([
		listSecuritiesAccounts(),
		listSecuritiesInstruments(),
		listSecuritiesTransactions(),
		listSecuritiesIncome(),
		listRsuVests(),
		listLossCarryovers(),
		listForeignTaxCarryovers()
	]);
	return {
		tab,
		accounts,
		instruments,
		transactions,
		income,
		rsuVests,
		lossCarryovers,
		foreignTaxCarryovers
	};
};
