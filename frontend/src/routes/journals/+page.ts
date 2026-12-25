import { listAccounts, listFiscalYears, listJournals } from '#lib/api/ledger';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ url }) => {
	const [fiscalYears, accounts] = await Promise.all([listFiscalYears(), listAccounts()]);
	const years = [...fiscalYears].sort((left, right) => right.year - left.year);
	const requested = Number(url.searchParams.get('year') ?? '');
	const selected = years.find((item) => item.year === requested) ?? years[0] ?? null;
	const journals = selected === null ? [] : await listJournals(selected.year);
	return {
		years,
		selectedYear: selected?.year ?? null,
		selectedStatus: selected?.status ?? null,
		accounts,
		journals
	};
};
