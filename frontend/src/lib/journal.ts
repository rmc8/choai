import type { Journal, JournalInput, JournalLine, Side, TaxCategory } from '#lib/api/types';
import { parseAmount } from '#lib/format';

export interface JournalLineDraft {
	side: Side;
	account_code: string;
	amount: string;
	tax_category: TaxCategory;
}

export interface JournalDraft {
	date: string;
	description: string;
	counterparty: string;
	source: string;
	lines: JournalLineDraft[];
}

export type BuildResult = { ok: true; input: JournalInput } | { ok: false; message: string };

/** フォームの入力文字列を API ペイロードに変換する（数値の解釈と空欄の正規化だけ。業務検証はサーバー）。 */
export function buildJournalInput(draft: JournalDraft): BuildResult {
	const lines: JournalLine[] = [];
	for (const [index, line] of draft.lines.entries()) {
		const amount = parseAmount(line.amount);
		if (amount === null) {
			return { ok: false, message: `${index + 1} 行目の金額を 0 以上の整数で入力してください` };
		}
		lines.push({
			side: line.side,
			account_code: line.account_code,
			amount,
			tax_category: line.tax_category
		});
	}
	const counterparty = draft.counterparty.trim();
	return {
		ok: true,
		input: {
			date: draft.date,
			description: draft.description,
			counterparty: counterparty === '' ? null : counterparty,
			source: draft.source,
			lines
		}
	};
}

export function defaultLine(side: Side): JournalLineDraft {
	return { side, account_code: '', amount: '', tax_category: 'out_of_scope' };
}

export function toJournalDraft(journal: Journal): JournalDraft {
	return {
		date: journal.date,
		description: journal.description,
		counterparty: journal.counterparty ?? '',
		source: journal.source,
		lines: journal.lines.map((line) => ({
			side: line.side,
			account_code: line.account_code,
			amount: String(line.amount),
			tax_category: line.tax_category
		}))
	};
}

/** 監査ログのスナップショットを 1 行に要約する（生の JSON は出さない）。 */
export function summarizeJournalSnapshot(value: unknown): string {
	if (typeof value !== 'object' || value === null) return '—';
	const date = 'date' in value && typeof value.date === 'string' ? value.date : '';
	const description =
		'description' in value && typeof value.description === 'string' ? value.description : '';
	const lineCount = 'lines' in value && Array.isArray(value.lines) ? value.lines.length : 0;
	if (date === '' && description === '') return '—';
	return `${date} ${description}（明細 ${lineCount} 行）`;
}
