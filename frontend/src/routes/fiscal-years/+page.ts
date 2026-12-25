import { listFiscalYears } from '#lib/api/ledger';
import type { PageLoad } from './$types';

export const load: PageLoad = async () => {
	return { years: await listFiscalYears() };
};
