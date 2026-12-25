import type {
	AmountLayout,
	ColumnRef,
	CsvEncoding,
	CsvImportProfile,
	ImportCandidateStatus,
	ImportRowError,
	Side,
	SourceKind,
	TaxCategory
} from '#lib/api/types';
import { parseIntegerField, type BuildResult } from '#lib/amounts';
import { parseAmount } from '#lib/format';

/** CSV 取込ファイルのクライアント側上限（16 MiB、base64 化前の生バイト数）。 */
export const MAX_IMPORT_FILE_BYTES = 16 * 1024 * 1024;

export const SOURCE_KIND_OPTIONS: readonly { value: SourceKind; label: string }[] = [
	{ value: 'bank_csv', label: '銀行 CSV' },
	{ value: 'card_csv', label: 'カード CSV' }
];

export const BASE_SIDE_OPTIONS: readonly { value: Side; label: string }[] = [
	{ value: 'debit', label: '借方' },
	{ value: 'credit', label: '貸方' }
];

export type AmountLayoutKind = 'signed' | 'withdrawal_deposit';

export const AMOUNT_LAYOUT_OPTIONS: readonly { value: AmountLayoutKind; label: string }[] = [
	{ value: 'signed', label: '1 列（符号付き）' },
	{ value: 'withdrawal_deposit', label: '2 列（出金・入金）' }
];

export function formatSourceKind(kind: SourceKind): string {
	return SOURCE_KIND_OPTIONS.find((item) => item.value === kind)?.label ?? kind;
}

export function formatCsvEncoding(encoding: CsvEncoding): string {
	return encoding === 'shift_jis' ? 'Shift_JIS' : 'UTF-8';
}

export function formatCandidateStatus(status: ImportCandidateStatus): string {
	switch (status.kind) {
		case 'new':
			return '新規';
		case 'duplicate_existing':
			return `既存と重複（仕訳 #${status.journal_id}）`;
		case 'duplicate_in_file':
			return 'ファイル内重複';
		case 'invalid':
			return `不正: ${status.message}`;
	}
}

export interface CsvImportProfileDraft {
	source: string;
	kind: SourceKind;
	base_account: string;
	base_side_for_positive: Side;
	positive_counter_account: string;
	negative_counter_account: string;
	positive_tax_category: TaxCategory;
	negative_tax_category: TaxCategory;
	date_column: string;
	amount_layout: AmountLayoutKind;
	amount_column: string;
	withdrawal_column: string;
	deposit_column: string;
	description_column: string;
	counterparty_column: string;
	header_rows: string;
	footer_rows: string;
}

export function defaultCsvImportProfileDraft(): CsvImportProfileDraft {
	return {
		source: '',
		kind: 'bank_csv',
		base_account: '',
		base_side_for_positive: 'debit',
		positive_counter_account: '',
		negative_counter_account: '',
		positive_tax_category: 'out_of_scope',
		negative_tax_category: 'out_of_scope',
		date_column: '',
		amount_layout: 'signed',
		amount_column: '',
		withdrawal_column: '',
		deposit_column: '',
		description_column: '',
		counterparty_column: '',
		header_rows: '1',
		footer_rows: '0'
	};
}

/**
 * 列指定文字列を `ColumnRef` に変換する。
 * - 前後空白を除去して空ならエラー（必須列）
 * - 全角/半角数字のみなら 0 始まりの列番号（整数）
 * - 負整数（例 `-1`）は列名として扱わずエラー
 * - それ以外は列名文字列
 */
export function parseColumnRef(
	label: string,
	raw: string
): { ok: true; value: ColumnRef } | { ok: false; message: string } {
	const trimmed = raw.trim();
	if (trimmed === '') {
		return { ok: false, message: `${label}を入力してください` };
	}
	if (/^[-−－][0-9０-９]+$/.test(trimmed)) {
		return { ok: false, message: `${label}の列番号は 0 以上の整数で入力してください` };
	}
	if (/^[0-9０-９]+$/.test(trimmed)) {
		const index = parseAmount(trimmed);
		if (index === null) {
			return { ok: false, message: `${label}の列番号は 0 以上の整数で入力してください` };
		}
		return { ok: true, value: index };
	}
	return { ok: true, value: trimmed };
}

/** 任意の列指定。空欄は `null`。 */
export function parseOptionalColumnRef(
	label: string,
	raw: string
): { ok: true; value: ColumnRef | null } | { ok: false; message: string } {
	if (raw.trim() === '') return { ok: true, value: null };
	return parseColumnRef(label, raw);
}

/** フォーム下書きを `CsvImportProfile` へ変換する（業務検証はサーバー）。 */
export function buildCsvImportProfile(
	draft: CsvImportProfileDraft
): BuildResult<CsvImportProfile> {
	const dateColumn = parseColumnRef('日付列', draft.date_column);
	if (!dateColumn.ok) return dateColumn;

	let amount: AmountLayout;
	if (draft.amount_layout === 'signed') {
		const column = parseColumnRef('金額列', draft.amount_column);
		if (!column.ok) return column;
		amount = { layout: 'signed', column: column.value };
	} else {
		const withdrawal = parseColumnRef('出金列', draft.withdrawal_column);
		if (!withdrawal.ok) return withdrawal;
		const deposit = parseColumnRef('入金列', draft.deposit_column);
		if (!deposit.ok) return deposit;
		amount = {
			layout: 'withdrawal_deposit',
			withdrawal: withdrawal.value,
			deposit: deposit.value
		};
	}

	const descriptionColumn = parseColumnRef('摘要列', draft.description_column);
	if (!descriptionColumn.ok) return descriptionColumn;

	const counterpartyColumn = parseOptionalColumnRef('取引先列', draft.counterparty_column);
	if (!counterpartyColumn.ok) return counterpartyColumn;

	const headerRows = parseIntegerField('先頭ヘッダ行数', draft.header_rows);
	if (!headerRows.ok) return headerRows;

	const footerRows = parseIntegerField('末尾除外行数', draft.footer_rows);
	if (!footerRows.ok) return footerRows;

	return {
		ok: true,
		input: {
			source: draft.source.trim(),
			kind: draft.kind,
			base_account: draft.base_account,
			base_side_for_positive: draft.base_side_for_positive,
			positive_counter_account: draft.positive_counter_account,
			negative_counter_account: draft.negative_counter_account,
			positive_tax_category: draft.positive_tax_category,
			negative_tax_category: draft.negative_tax_category,
			date_column: dateColumn.value,
			amount,
			description_column: descriptionColumn.value,
			counterparty_column: counterpartyColumn.value,
			header_rows: headerRows.value,
			footer_rows: footerRows.value
		}
	};
}

/** バイト列を標準 base64（パディングあり）へ変換する。チャンク処理でスタック溢れを防ぐ。 */
export function toBase64(bytes: ArrayBuffer): string {
	const view = new Uint8Array(bytes);
	if (view.length === 0) return '';
	// 3 の倍数で区切ると、チャンクごとの base64 を連結した結果が全体の base64 と一致する
	// （巨大な二進文字列を 1 本に結合しない）。
	const chunkSize = 3 * 0x2000;
	const parts: string[] = [];
	for (let offset = 0; offset < view.length; offset += chunkSize) {
		const slice = view.subarray(offset, Math.min(offset + chunkSize, view.length));
		parts.push(btoa(String.fromCharCode(...slice)));
	}
	return parts.join('');
}

/** 422 `ApiError.details` から行エラー配列を安全に抽出する。 */
export function extractImportRowErrors(details: unknown): ImportRowError[] {
	if (!Array.isArray(details)) return [];
	const items: readonly unknown[] = details;
	const rows: ImportRowError[] = [];
	for (const item of items) {
		if (typeof item !== 'object' || item === null) continue;
		if (
			'row_number' in item &&
			typeof item.row_number === 'number' &&
			'message' in item &&
			typeof item.message === 'string'
		) {
			rows.push({ row_number: item.row_number, message: item.message });
		}
	}
	return rows;
}
