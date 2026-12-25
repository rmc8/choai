import { listFxRates } from '#lib/api/fx';
import { isFxTab, type FxTab } from '#lib/fx';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url }) => {
	const tabParam = url.searchParams.get('tab');
	const tab: FxTab = isFxTab(tabParam) ? tabParam : 'rates';
	const rates = await listFxRates();
	return { tab, rates };
};
