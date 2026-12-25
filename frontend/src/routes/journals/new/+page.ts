import { listAccounts, listFiscalYears } from '#lib/api/ledger';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url }) => {
	const [accounts, fiscalYears] = await Promise.all([listAccounts(), listFiscalYears()]);
	const requested = Number(url.searchParams.get('year') ?? '');
	const selected = fiscalYears.find((item) => item.year === requested) ?? null;
	return { accounts, year: selected?.year ?? null };
};
