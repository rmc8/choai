import type { PageLoad } from './$types';
import { DEFAULT_TAX_YEAR, type TaxTab } from '#lib/tax';

export const load: PageLoad = ({ url }) => {
	const tabParam = url.searchParams.get('tab');
	const tab: TaxTab = tabParam === 'foreign' ? 'foreign' : 'income';
	const yearText = url.searchParams.get('year') ?? '';
	const year = /^\d{4}$/.test(yearText) ? Number(yearText) : DEFAULT_TAX_YEAR;
	return { tab, year };
};
