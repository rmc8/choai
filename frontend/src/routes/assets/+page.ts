import { listAssets, listDepreciationPosts } from '#lib/api/assets';
import { listAccounts, listFiscalYears } from '#lib/api/ledger';
import { isAssetsTab, type AssetsTab } from '#lib/assets';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url }) => {
	const tabParam = url.searchParams.get('tab');
	const tab: AssetsTab = isAssetsTab(tabParam) ? tabParam : 'list';
	const [assets, accounts, fiscalYears] = await Promise.all([
		listAssets(),
		listAccounts(),
		listFiscalYears()
	]);
	const latestYear =
		fiscalYears.length > 0 ? Math.max(...fiscalYears.map((fy) => fy.year)) : null;
	const yearParam = url.searchParams.get('year') ?? '';
	const parsedYear = /^\d{4}$/.test(yearParam) ? Number(yearParam) : null;
	const selectedYear =
		parsedYear !== null && fiscalYears.some((fy) => fy.year === parsedYear)
			? parsedYear
			: latestYear;
	const posts = selectedYear === null ? [] : await listDepreciationPosts(selectedYear);
	return {
		tab,
		assets,
		accounts,
		fiscalYears,
		selectedYear,
		defaultThroughYear: latestYear ?? 2025,
		posts
	};
};
