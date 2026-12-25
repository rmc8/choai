import { describe, expect, it } from 'vitest';
import {
	buildJournalInput,
	defaultLine,
	summarizeJournalSnapshot,
	toJournalDraft
} from '#lib/journal';
import type { Journal } from '#lib/api/types';

describe('buildJournalInput', () => {
	it('金額を整数へ変換し、空の相手先を null にする', () => {
		const result = buildJournalInput({
			date: '2025-01-10',
			description: '売上',
			counterparty: '  ',
			source: 'manual',
			lines: [
				{ side: 'debit', account_code: '1001', amount: '1,000', tax_category: 'out_of_scope' },
				{ side: 'credit', account_code: '4001', amount: '１０００', tax_category: 'taxable_sale_10' }
			]
		});
		expect(result).toEqual({
			ok: true,
			input: {
				date: '2025-01-10',
				description: '売上',
				counterparty: null,
				source: 'manual',
				lines: [
					{ side: 'debit', account_code: '1001', amount: 1000, tax_category: 'out_of_scope' },
					{ side: 'credit', account_code: '4001', amount: 1000, tax_category: 'taxable_sale_10' }
				]
			}
		});
	});

	it('相手先があれば trim して残す', () => {
		const result = buildJournalInput({
			date: '2025-01-10',
			description: '仕入',
			counterparty: ' 株式会社A ',
			source: 'manual',
			lines: [
				{ side: 'debit', account_code: '5001', amount: '500', tax_category: 'out_of_scope' },
				{ side: 'credit', account_code: '1001', amount: '500', tax_category: 'out_of_scope' }
			]
		});
		expect(result.ok).toBe(true);
		if (result.ok) expect(result.input.counterparty).toBe('株式会社A');
	});

	it('金額が解釈できなければ行番号つきのメッセージ', () => {
		const result = buildJournalInput({
			date: '2025-01-10',
			description: '売上',
			counterparty: '',
			source: 'manual',
			lines: [
				{ side: 'debit', account_code: '1001', amount: '1000', tax_category: 'out_of_scope' },
				{ side: 'credit', account_code: '4001', amount: '', tax_category: 'out_of_scope' }
			]
		});
		expect(result).toEqual({ ok: false, message: '2 行目の金額を 0 以上の整数で入力してください' });
	});
});

describe('toJournalDraft', () => {
	it('仕訳を編集用ドラフトへ戻す', () => {
		const journal: Journal = {
			id: 1,
			fiscal_year: 2025,
			date: '2025-01-10',
			description: '売上',
			counterparty: null,
			source: 'manual',
			content_hash: 'abc',
			lines: [
				{ side: 'debit', account_code: '1001', amount: 1000, tax_category: 'out_of_scope' },
				{ side: 'credit', account_code: '4001', amount: 1000, tax_category: 'taxable_sale_10' }
			]
		};
		const draft = toJournalDraft(journal);
		expect(draft.counterparty).toBe('');
		expect(draft.lines[0]).toEqual({
			side: 'debit',
			account_code: '1001',
			amount: '1000',
			tax_category: 'out_of_scope'
		});
		expect(defaultLine('credit').side).toBe('credit');
	});
});

describe('summarizeJournalSnapshot', () => {
	it('日付・摘要・明細行数を返す', () => {
		expect(
			summarizeJournalSnapshot({
				date: '2025-01-10',
				description: '売上',
				lines: [{}, {}]
			})
		).toBe('2025-01-10 売上（明細 2 行）');
	});

	it('形が違えば —', () => {
		expect(summarizeJournalSnapshot(null)).toBe('—');
		expect(summarizeJournalSnapshot({ foo: 1 })).toBe('—');
	});
});
