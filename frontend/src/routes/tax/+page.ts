import { listSecuritiesAccounts, listSecuritiesInstruments } from '#lib/api/securities';
import { DEFAULT_TAX_YEAR, type TaxTab } from '#lib/tax';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url }) => {
	const tabParam = url.searchParams.get('tab');
	const tab: TaxTab =
		tabParam === 'foreign' ||
		tabParam === 'securities' ||
		tabParam === 'consumption' ||
		tabParam === 'resident' ||
		tabParam === 'housing'
			? tabParam
			: 'income';
	const yearText = url.searchParams.get('year') ?? '';
	const year = /^\d{4}$/.test(yearText) ? Number(yearText) : DEFAULT_TAX_YEAR;
	if (tab === 'securities') {
		const [accounts, instruments] = await Promise.all([
			listSecuritiesAccounts(),
			listSecuritiesInstruments()
		]);
		return { tab, year, accounts, instruments };
	}
	return { tab, year, accounts: [], instruments: [] };
};
