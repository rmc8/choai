import { error } from '@sveltejs/kit';
import { ApiError } from '#lib/api/errors';
import { getJournal, getJournalAudit, listAccounts } from '#lib/api/ledger';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params }) => {
	const id = Number(params.id);
	if (!Number.isInteger(id) || id <= 0) {
		error(404, '仕訳が見つかりません');
	}
	try {
		const [accounts, journal, audit] = await Promise.all([
			listAccounts(),
			getJournal(id),
			getJournalAudit(id)
		]);
		return { accounts, journal, audit };
	} catch (cause) {
		if (cause instanceof ApiError && cause.status === 404) {
			error(404, '仕訳が見つかりません');
		}
		throw cause;
	}
};
