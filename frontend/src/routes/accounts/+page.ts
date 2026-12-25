import { listAccounts } from '#lib/api/ledger';
import type { PageLoad } from './$types';

export const load: PageLoad = async () => {
	return { accounts: await listAccounts() };
};
