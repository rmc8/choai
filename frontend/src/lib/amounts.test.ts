import { describe, expect, it } from 'vitest';
import {
	parseAmountField,
	parseAmounts,
	parseIntegerField,
	parseOptionalAmountField
} from '#lib/amounts';

describe('parseAmounts', () => {
	it('空欄を 0 にし、全角数字・カンマを整数へ変換する', () => {
		const result = parseAmounts(
			{ a: '金額 A', b: '金額 B', c: '金額 C' },
			{ a: '', b: '１，０００', c: ' 250 ' }
		);
		expect(result).toEqual({ ok: true, values: { a: 0, b: 1000, c: 250 } });
	});

	it('非数値・負数はラベル付きのメッセージで失敗する', () => {
		expect(parseAmounts({ a: '金額 A' }, { a: 'abc' })).toEqual({
			ok: false,
			message: '金額 Aは 0 以上の整数で入力してください'
		});
		expect(parseAmounts({ a: '金額 A' }, { a: '-1' })).toEqual({
			ok: false,
			message: '金額 Aは 0 以上の整数で入力してください'
		});
	});
});

describe('parseAmountField', () => {
	it('空欄は 0、数値は整数へ変換する', () => {
		expect(parseAmountField('手数料', '')).toEqual({ ok: true, value: 0 });
		expect(parseAmountField('手数料', ' 1,200 ')).toEqual({ ok: true, value: 1200 });
	});

	it('非数値はメッセージを返す', () => {
		expect(parseAmountField('手数料', '1.5')).toEqual({
			ok: false,
			message: '手数料は 0 以上の整数で入力してください'
		});
	});
});

describe('parseOptionalAmountField', () => {
	it('空欄は undefined で送らない', () => {
		expect(parseOptionalAmountField('単価', '  ')).toEqual({ ok: true, value: undefined });
		expect(parseOptionalAmountField('単価', '980')).toEqual({ ok: true, value: 980 });
	});

	it('非数値はメッセージを返す', () => {
		expect(parseOptionalAmountField('単価', 'x')).toEqual({
			ok: false,
			message: '単価は 0 以上の整数で入力してください'
		});
	});
});

describe('parseIntegerField', () => {
	it('空欄と非数値はエラー、整数は変換する', () => {
		expect(parseIntegerField('数量', '')).toEqual({
			ok: false,
			message: '数量を整数で入力してください'
		});
		expect(parseIntegerField('数量', '12a')).toEqual({
			ok: false,
			message: '数量を整数で入力してください'
		});
		expect(parseIntegerField('数量', '１００')).toEqual({ ok: true, value: 100 });
	});
});
