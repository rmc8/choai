import { describe, expect, it } from 'vitest';
import {
	formatAccountCategory,
	formatSide,
	formatTaxCategory,
	formatYen,
	normalizeDigits,
	parseAmount
} from '#lib/format';

describe('formatYen', () => {
	it('3 桁区切りで表示する', () => {
		expect(formatYen(0)).toBe('0');
		expect(formatYen(1234)).toBe('1,234');
		expect(formatYen(1000000)).toBe('1,000,000');
	});

	it('負値には △ を付ける', () => {
		expect(formatYen(-1234)).toBe('△1,234');
		expect(formatYen(-1)).toBe('△1');
	});
});

describe('normalizeDigits / parseAmount', () => {
	it('全角数字とカンマを半角に正規化する', () => {
		expect(normalizeDigits('１２３，４５６')).toBe('123456');
		expect(normalizeDigits(' 1,234 ')).toBe('1234');
	});

	it('非負の整数を変換する', () => {
		expect(parseAmount('0')).toBe(0);
		expect(parseAmount('１２３４')).toBe(1234);
		expect(parseAmount('1,234')).toBe(1234);
	});

	it('空・負値・非数字・小数は null', () => {
		expect(parseAmount('')).toBeNull();
		expect(parseAmount('-100')).toBeNull();
		expect(parseAmount('1.5')).toBeNull();
		expect(parseAmount('abc')).toBeNull();
		expect(parseAmount('9'.repeat(20))).toBeNull();
	});
});

describe('ラベル', () => {
	it('区分・借方貸方・税区分を日本語化する', () => {
		expect(formatSide('debit')).toBe('借方');
		expect(formatSide('credit')).toBe('貸方');
		expect(formatAccountCategory('asset')).toBe('資産');
		expect(formatAccountCategory('expense')).toBe('費用');
		expect(formatTaxCategory('taxable_sale_10')).toBe('課税売上 10%');
	});
});
