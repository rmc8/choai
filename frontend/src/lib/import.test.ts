import { describe, expect, it } from 'vitest';
import {
	buildCsvImportProfile,
	defaultCsvImportProfileDraft,
	extractImportRowErrors,
	formatCandidateStatus,
	formatCsvEncoding,
	formatSourceKind,
	parseColumnRef,
	toBase64
} from '#lib/import';

describe('parseColumnRef', () => {
	it('半角・全角数字のみの文字列は 0 始まりの列番号にする', () => {
		expect(parseColumnRef('日付列', '0')).toEqual({ ok: true, value: 0 });
		expect(parseColumnRef('日付列', ' ２ ')).toEqual({ ok: true, value: 2 });
	});

	it('それ以外の文字列は列名にする', () => {
		expect(parseColumnRef('日付列', ' 取引日 ')).toEqual({ ok: true, value: '取引日' });
		expect(parseColumnRef('日付列', '1,2')).toEqual({ ok: true, value: '1,2' });
	});

	it('空欄・負の列番号はエラーにする', () => {
		expect(parseColumnRef('日付列', '   ')).toEqual({
			ok: false,
			message: '日付列を入力してください'
		});
		expect(parseColumnRef('日付列', '-1')).toEqual({
			ok: false,
			message: '日付列の列番号は 0 以上の整数で入力してください'
		});
	});
});

describe('buildCsvImportProfile', () => {
	it('signed レイアウトを組み立てる', () => {
		const result = buildCsvImportProfile({
			...defaultCsvImportProfileDraft(),
			source: ' mufg-bank ',
			base_account: '1010',
			positive_counter_account: '4010',
			negative_counter_account: '5010',
			date_column: '日付',
			amount_layout: 'signed',
			amount_column: '1',
			description_column: '摘要',
			counterparty_column: ''
		});
		expect(result).toEqual({
			ok: true,
			input: {
				source: 'mufg-bank',
				kind: 'bank_csv',
				base_account: '1010',
				base_side_for_positive: 'debit',
				positive_counter_account: '4010',
				negative_counter_account: '5010',
				positive_tax_category: 'out_of_scope',
				negative_tax_category: 'out_of_scope',
				date_column: '日付',
				amount: { layout: 'signed', column: 1 },
				description_column: '摘要',
				counterparty_column: null,
				header_rows: 1,
				footer_rows: 0
			}
		});
	});

	it('withdrawal_deposit レイアウトと取引先列を組み立てる', () => {
		const result = buildCsvImportProfile({
			...defaultCsvImportProfileDraft(),
			source: 'smbc',
			kind: 'card_csv',
			base_account: '2010',
			base_side_for_positive: 'credit',
			positive_counter_account: '4010',
			negative_counter_account: '5010',
			date_column: '0',
			amount_layout: 'withdrawal_deposit',
			withdrawal_column: '出金',
			deposit_column: '入金',
			description_column: '2',
			counterparty_column: '取引先',
			header_rows: '2',
			footer_rows: '1'
		});
		expect(result.ok).toBe(true);
		if (!result.ok) return;
		expect(result.input.amount).toEqual({
			layout: 'withdrawal_deposit',
			withdrawal: '出金',
			deposit: '入金'
		});
		expect(result.input.counterparty_column).toBe('取引先');
		expect(result.input.header_rows).toBe(2);
		expect(result.input.footer_rows).toBe(1);
	});

	it('ヘッダ行数が非整数ならエラー', () => {
		expect(
			buildCsvImportProfile({
				...defaultCsvImportProfileDraft(),
				date_column: '0',
				amount_column: '1',
				description_column: '2',
				header_rows: 'x'
			})
		).toEqual({ ok: false, message: '先頭ヘッダ行数を整数で入力してください' });
	});
});

describe('toBase64', () => {
	it('空バイト列と既知の文字列・バイナリを変換する', () => {
		expect(toBase64(new Uint8Array([]).buffer)).toBe('');
		expect(toBase64(new TextEncoder().encode('hello,world').buffer)).toBe('aGVsbG8sd29ybGQ=');
		expect(toBase64(new Uint8Array([0x00, 0xff, 0x10]).buffer)).toBe('AP8Q');
	});

	it('チャンク境界をまたぐ大きい入力でも全体の base64 と一致する', () => {
		const bytes = new Uint8Array(3 * 0x2000 * 3 + 7);
		for (let index = 0; index < bytes.length; index += 1) {
			bytes[index] = (index * 31) % 256;
		}
		expect(toBase64(bytes.buffer)).toBe(referenceBase64(bytes));
	});
});

const BASE64_ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

/** チャンク化しない素朴な base64 実装（テスト用の参照値）。 */
function referenceBase64(bytes: Uint8Array): string {
	let out = '';
	for (let index = 0; index < bytes.length; index += 3) {
		const b0 = bytes[index] ?? 0;
		const b1 = bytes[index + 1] ?? 0;
		const b2 = bytes[index + 2] ?? 0;
		const triplet = (b0 << 16) | (b1 << 8) | b2;
		const remaining = bytes.length - index;
		out += BASE64_ALPHABET.charAt((triplet >> 18) & 63);
		out += BASE64_ALPHABET.charAt((triplet >> 12) & 63);
		out += remaining > 1 ? BASE64_ALPHABET.charAt((triplet >> 6) & 63) : '=';
		out += remaining > 2 ? BASE64_ALPHABET.charAt(triplet & 63) : '=';
	}
	return out;
}

describe('表示・エラー詳細ヘルパー', () => {
	it('種別・文字コード・候補状態を日本語で整形する', () => {
		expect(formatSourceKind('bank_csv')).toBe('銀行 CSV');
		expect(formatSourceKind('card_csv')).toBe('カード CSV');
		expect(formatCsvEncoding('utf8')).toBe('UTF-8');
		expect(formatCsvEncoding('shift_jis')).toBe('Shift_JIS');
		expect(formatCandidateStatus({ kind: 'new' })).toBe('新規');
		expect(formatCandidateStatus({ kind: 'duplicate_existing', journal_id: 12 })).toBe(
			'既存と重複（仕訳 #12）'
		);
		expect(formatCandidateStatus({ kind: 'duplicate_in_file' })).toBe('ファイル内重複');
		expect(formatCandidateStatus({ kind: 'invalid', message: '日付が不正' })).toBe(
			'不正: 日付が不正'
		);
	});

	it('422 details から行エラー配列を抽出する', () => {
		expect(
			extractImportRowErrors([
				{ row_number: 2, message: '金額が不正です' },
				{ invalid: true },
				{ row_number: 5, message: '日付が不正です' }
			])
		).toEqual([
			{ row_number: 2, message: '金額が不正です' },
			{ row_number: 5, message: '日付が不正です' }
		]);
		expect(extractImportRowErrors(null)).toEqual([]);
	});
});
