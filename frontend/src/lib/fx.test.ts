import { describe, expect, it } from 'vitest';
import {
	buildConvertFxRequest,
	buildNewFxRate,
	defaultConvertFxDraft,
	defaultFxRateDraft,
	formatRateFraction,
	formatRateKind,
	formatRateOrigin,
	isFxTab
} from '#lib/fx';

describe('fx helpers', () => {
	it('タブ判定は rates / convert のみ通す', () => {
		expect(isFxTab('rates')).toBe(true);
		expect(isFxTab('convert')).toBe(true);
		expect(isFxTab('other')).toBe(false);
		expect(isFxTab(null)).toBe(false);
	});

	it('表示ヘルパーは種別・取得区分・分数を整形する', () => {
		expect(formatRateKind('ttm')).toBe('TTM');
		expect(formatRateKind('tts')).toBe('TTS');
		expect(formatRateKind('ttb')).toBe('TTB');
		expect(formatRateOrigin('bank_public')).toBe('銀行公表');
		expect(formatRateOrigin('official')).toBe('公式');
		expect(formatRateOrigin('manual')).toBe('手入力');
		expect(formatRateOrigin('csv')).toBe('CSV');
		expect(formatRateFraction(15785, 100)).toBe('15785 / 100');
	});
});

describe('buildNewFxRate', () => {
	it('既定値は denominator=100, origin=manual, kind=ttm', () => {
		const draft = defaultFxRateDraft();
		expect(draft.denominator).toBe('100');
		expect(draft.origin).toBe('manual');
		expect(draft.kind).toBe('ttm');
	});

	it('USD/JPY 固定で組み立て、verified_on が空なら省略する', () => {
		expect(
			buildNewFxRate({
				rate_date: ' 2025-03-15 ',
				kind: 'ttm',
				numerator: '14,950',
				denominator: '100',
				source: ' mufg-ttm ',
				origin: 'bank_public',
				acquired_on: '2025-03-16',
				verified_on: '   '
			})
		).toEqual({
			ok: true,
			input: {
				rate_date: '2025-03-15',
				base: 'USD',
				quote: 'JPY',
				kind: 'ttm',
				numerator: 14950,
				denominator: 100,
				source: 'mufg-ttm',
				origin: 'bank_public',
				acquired_on: '2025-03-16'
			}
		});
	});

	it('verified_on を入力した場合は含める', () => {
		const result = buildNewFxRate({
			rate_date: '2025-03-15',
			kind: 'tts',
			numerator: '15050',
			denominator: '100',
			source: 'mufg-tts',
			origin: 'manual',
			acquired_on: '2025-03-16',
			verified_on: '2025-03-17'
		});
		expect(result.ok).toBe(true);
		if (result.ok) expect(result.input.verified_on).toBe('2025-03-17');
	});

	it('分子・分母が非整数や空欄ならエラー', () => {
		expect(buildNewFxRate({ ...defaultFxRateDraft(), numerator: '' })).toEqual({
			ok: false,
			message: '分子を整数で入力してください'
		});
		expect(
			buildNewFxRate({ ...defaultFxRateDraft(), numerator: '15000', denominator: 'abc' })
		).toEqual({
			ok: false,
			message: '分母を整数で入力してください'
		});
	});
});

describe('buildConvertFxRequest', () => {
	it('USD 固定・rounding 既定 floor で組み立てる', () => {
		const draft = defaultConvertFxDraft();
		expect(draft.rounding).toBe('floor');
		expect(
			buildConvertFxRequest({
				amount_minor: '１２３４',
				date: ' 2025-03-15 ',
				kind: 'ttm',
				source: ' mufg-ttm ',
				rounding: 'ceil'
			})
		).toEqual({
			ok: true,
			input: {
				amount_minor: 1234,
				currency: 'USD',
				date: '2025-03-15',
				kind: 'ttm',
				source: 'mufg-ttm',
				rounding: 'ceil'
			}
		});
	});

	it('金額が空・非整数ならエラー', () => {
		expect(buildConvertFxRequest(defaultConvertFxDraft())).toEqual({
			ok: false,
			message: '金額（USD セント）を整数で入力してください'
		});
		expect(buildConvertFxRequest({ ...defaultConvertFxDraft(), amount_minor: '12.34' })).toEqual({
			ok: false,
			message: '金額（USD セント）を整数で入力してください'
		});
	});
});
