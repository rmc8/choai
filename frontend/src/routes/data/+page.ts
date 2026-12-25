import { listImportSources } from '#lib/api/imports';
import { listAccounts } from '#lib/api/ledger';
import { isDataTab, type DataTab } from '#lib/data';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url }) => {
	const tabParam = url.searchParams.get('tab');
	const tab: DataTab = isDataTab(tabParam) ? tabParam : 'import';
	const [accounts, sources] = await Promise.all([listAccounts(), listImportSources()]);
	return { tab, accounts, sources };
};
