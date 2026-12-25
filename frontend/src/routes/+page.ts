import { listFiscalYears, verifyLedger } from '#lib/api/ledger';
import type { PageLoad } from './$types';

export const load: PageLoad = async () => {
	const [years, verify] = await Promise.all([listFiscalYears(), verifyLedger()]);
	return { years, verify };
};
