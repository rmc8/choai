import type {
	ConvertFxRequest,
	FxRounding,
	NewFxRate,
	RateKind,
	RateOrigin
} from '#lib/api/types';
import { parseIntegerField, type BuildResult } from '#lib/amounts';
import { FX_ROUNDING_OPTIONS, RATE_KIND_OPTIONS } from '#lib/securities';

export type FxTab = 'rates' | 'convert';

export function isFxTab(value: string | null | undefined): value is FxTab {
	return value === 'rates' || value === 'convert';
}

export const RATE_ORIGIN_OPTIONS: readonly { value: RateOrigin; label: string }[] = [
	{ value: 'bank_public', label: '銀行公表' },
	{ value: 'official', label: '公式' },
	{ value: 'manual', label: '手入力' },
	{ value: 'csv', label: 'CSV' }
];

export function formatRateKind(kind: RateKind): string {
	switch (kind) {
		case 'ttm':
			return 'TTM';
		case 'tts':
			return 'TTS';
		case 'ttb':
			return 'TTB';
	}
}

export function formatRateOrigin(origin: RateOrigin): string {
	return RATE_ORIGIN_OPTIONS.find((item) => item.value === origin)?.label ?? origin;
}

export function formatRateFraction(numerator: number, denominator: number): string {
	return `${numerator} / ${denominator}`;
}

export interface FxRateDraft {
	rate_date: string;
	kind: RateKind;
	numerator: string;
	denominator: string;
	source: string;
	origin: RateOrigin;
	acquired_on: string;
	verified_on: string;
}

export function defaultFxRateDraft(): FxRateDraft {
	return {
		rate_date: '',
		kind: 'ttm',
		numerator: '',
		denominator: '100',
		source: '',
		origin: 'manual',
		acquired_on: '',
		verified_on: ''
	};
}

/** フォーム下書きを `POST /v1/fx/rates` のペイロードへ変換する（業務検証はサーバー）。 */
export function buildNewFxRate(draft: FxRateDraft): BuildResult<NewFxRate> {
	const numerator = parseIntegerField('分子', draft.numerator);
	if (!numerator.ok) return numerator;
	const denominator = parseIntegerField('分母', draft.denominator);
	if (!denominator.ok) return denominator;
	const verifiedOn = draft.verified_on.trim();
	const input: NewFxRate = {
		rate_date: draft.rate_date.trim(),
		base: 'USD',
		quote: 'JPY',
		kind: draft.kind,
		numerator: numerator.value,
		denominator: denominator.value,
		source: draft.source.trim(),
		origin: draft.origin,
		acquired_on: draft.acquired_on.trim()
	};
	if (verifiedOn !== '') {
		input.verified_on = verifiedOn;
	}
	return { ok: true, input };
}

export interface ConvertFxDraft {
	amount_minor: string;
	date: string;
	kind: RateKind;
	source: string;
	rounding: FxRounding;
}

export function defaultConvertFxDraft(): ConvertFxDraft {
	return {
		amount_minor: '',
		date: '',
		kind: 'ttm',
		source: '',
		rounding: 'floor'
	};
}

/** フォーム下書きを `POST /v1/fx/convert` のペイロードへ変換する（業務検証はサーバー）。 */
export function buildConvertFxRequest(draft: ConvertFxDraft): BuildResult<ConvertFxRequest> {
	const amount = parseIntegerField('金額（USD セント）', draft.amount_minor);
	if (!amount.ok) return amount;
	return {
		ok: true,
		input: {
			amount_minor: amount.value,
			currency: 'USD',
			date: draft.date.trim(),
			kind: draft.kind,
			source: draft.source.trim(),
			rounding: draft.rounding
		}
	};
}

export { FX_ROUNDING_OPTIONS, RATE_KIND_OPTIONS };
