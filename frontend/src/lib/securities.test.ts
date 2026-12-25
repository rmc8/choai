import { describe, expect, it } from 'vitest';
import {
	buildAccountInput,
	buildForeignTaxCarryover,
	buildIncomeRequest,
	buildInstrumentInput,
	buildLossCarryover,
	buildRsuVestRequest,
	buildTransactionRequest,
	defaultAccountDraft,
	defaultFxDraft,
	defaultIncomeDraft,
	defaultInstrumentDraft,
	defaultRsuDraft,
	defaultTransactionDraft,
	formatMinorUnits,
	isSecuritiesTab
} from '#lib/securities';

describe('formatMinorUnits', () => {
	it('JPY は 3 桁区切り＋円、USD は 2 桁小数＋USD', () => {
		expect(formatMinorUnits(123456, 'JPY')).toBe('123,456 円');
		expect(formatMinorUnits(12345, 'USD')).toBe('123.45 USD');
		expect(formatMinorUnits(5, 'USD')).toBe('0.05 USD');
		expect(formatMinorUnits(-12345, 'USD')).toBe('-123.45 USD');
	});
});

describe('isSecuritiesTab', () => {
	it('既知のタブだけ許可する', () => {
		expect(isSecuritiesTab('accounts')).toBe(true);
		expect(isSecuritiesTab('carryovers')).toBe(true);
		expect(isSecuritiesTab('unknown')).toBe(false);
		expect(isSecuritiesTab(null)).toBe(false);
	});
});

describe('buildAccountInput / buildInstrumentInput', () => {
	it('名前を trim し、空はエラー', () => {
		expect(buildAccountInput({ name: ' 楽天 ', broker: ' 楽天証券 ', kind: 'nisa' })).toEqual({
			ok: true,
			input: { name: '楽天', broker: '楽天証券', kind: 'nisa' }
		});
		expect(defaultAccountDraft()).toEqual({ name: '', broker: '', kind: 'general' });
		expect(buildAccountInput({ name: '  ', broker: '楽天証券', kind: 'general' })).toEqual({
			ok: false,
			message: '口座名を入力してください'
		});
		expect(
			buildInstrumentInput({ symbol: 'VT', name: 'Vanguard', kind: 'foreign_listed_stock', currency: 'USD' })
		).toEqual({
			ok: true,
			input: { symbol: 'VT', name: 'Vanguard', kind: 'foreign_listed_stock', currency: 'USD' }
		});
		expect(defaultInstrumentDraft().currency).toBe('JPY');
		expect(buildInstrumentInput({ ...defaultInstrumentDraft(), symbol: ' ' })).toEqual({
			ok: false,
			message: '銘柄コードを入力してください'
		});
	});
});

describe('defaultFxDraft', () => {
	it('既定値は rounding=floor・denominator=100・source 空', () => {
		expect(defaultFxDraft('tts')).toEqual({
			rate_date: '',
			kind: 'tts',
			source: '',
			numerator: '',
			denominator: '100',
			rounding: 'floor'
		});
	});
});

describe('buildTransactionRequest', () => {
	it('JPY は FX・約定日を送らず、空の任意項目を落とす', () => {
		const draft = {
			...defaultTransactionDraft(),
			account_id: '1',
			instrument_id: '2',
			trade_date: '2025-03-03',
			quantity: '１００',
			gross_amount: '1,000',
			memo: '  '
		};
		expect(buildTransactionRequest(draft, 'JPY')).toEqual({
			ok: true,
			input: {
				account_id: 1,
				instrument_id: 2,
				kind: 'buy',
				trade_date: '2025-03-03',
				quantity: 100,
				gross_amount: 1000,
				fee: 0,
				withholding_tax: 0
			}
		});
	});

	it('USD は約定日と FX スナップショットを必須にし、単価・メモを任意で送る', () => {
		const draft = {
			...defaultTransactionDraft(),
			account_id: '1',
			instrument_id: '3',
			kind: 'sell' as const,
			trade_date: '2025-06-02',
			contract_date: '2025-06-02',
			quantity: '10',
			price: '12050',
			gross_amount: '12345',
			fee: '5',
			withholding_tax: '100',
			memo: ' 売却 ',
			fx: {
				rate_date: '2025-06-02',
				kind: 'ttb' as const,
				source: ' mufg-ttb ',
				numerator: '15500',
				denominator: '100',
				rounding: 'ceil' as const
			}
		};
		expect(buildTransactionRequest(draft, 'USD')).toEqual({
			ok: true,
			input: {
				account_id: 1,
				instrument_id: 3,
				kind: 'sell',
				trade_date: '2025-06-02',
				contract_date: '2025-06-02',
				quantity: 10,
				price: 12050,
				gross_amount: 12345,
				fee: 5,
				withholding_tax: 100,
				memo: '売却',
				fx: {
					rate_date: '2025-06-02',
					kind: 'ttb',
					source: 'mufg-ttb',
					numerator: 15500,
					denominator: 100,
					rounding: 'ceil'
				}
			}
		});
	});

	it('USD で約定日・FX が欠けるとフォーム内エラー', () => {
		const draft = {
			...defaultTransactionDraft(),
			account_id: '1',
			instrument_id: '3',
			trade_date: '2025-06-02',
			quantity: '10',
			gross_amount: '12345'
		};
		expect(buildTransactionRequest(draft, 'USD')).toEqual({
			ok: false,
			message: '約定日を入力してください'
		});
		expect(
			buildTransactionRequest({ ...draft, contract_date: '2025-06-02' }, 'USD')
		).toEqual({ ok: false, message: '円換算レートのレート日を入力してください' });
		expect(
			buildTransactionRequest(
				{
					...draft,
					contract_date: '2025-06-02',
					fx: { ...defaultFxDraft('ttb'), rate_date: '2025-06-02' }
				},
				'USD'
			)
		).toEqual({ ok: false, message: '円換算レートのレート出所を入力してください' });
	});

	it('非数値の数量・口座未選択はエラー', () => {
		const draft = {
			...defaultTransactionDraft(),
			account_id: '1',
			instrument_id: '2',
			trade_date: '2025-03-03',
			quantity: 'x'
		};
		expect(buildTransactionRequest(draft, 'JPY')).toEqual({
			ok: false,
			message: '数量を整数で入力してください'
		});
		expect(
			buildTransactionRequest({ ...defaultTransactionDraft(), instrument_id: '2' }, 'JPY')
		).toEqual({ ok: false, message: '口座を選択してください' });
	});
});

describe('buildIncomeRequest', () => {
	it('JPY は FX なしで外国源泉税・国内源泉徴収税額を送る', () => {
		const draft = {
			...defaultIncomeDraft(),
			account_id: '1',
			instrument_id: '2',
			kind: 'fund_distribution' as const,
			paid_on: '2025-04-01',
			gross_amount: '5000',
			foreign_tax: '100',
			withholding_tax: '800'
		};
		expect(buildIncomeRequest(draft, 'JPY')).toEqual({
			ok: true,
			input: {
				account_id: 1,
				instrument_id: 2,
				kind: 'fund_distribution',
				paid_on: '2025-04-01',
				gross_amount: 5000,
				foreign_tax: 100,
				withholding_tax: 800
			}
		});
	});

	it('USD は FX 必須、既定 kind は ttm', () => {
		const base = {
			...defaultIncomeDraft(),
			account_id: '1',
			instrument_id: '3',
			paid_on: '2025-04-01',
			gross_amount: '1025',
			foreign_tax: '150'
		};
		expect(defaultIncomeDraft().fx.kind).toBe('ttm');
		expect(buildIncomeRequest(base, 'USD')).toEqual({
			ok: false,
			message: '円換算レートのレート日を入力してください'
		});
		expect(
			buildIncomeRequest(
				{
					...base,
					fx: {
						rate_date: '2025-04-01',
						kind: 'ttm',
						source: 'mufg-ttm',
						numerator: '14720',
						denominator: '100',
						rounding: 'floor'
					}
				},
				'USD'
			)
		).toEqual({
			ok: true,
			input: {
				account_id: 1,
				instrument_id: 3,
				kind: 'dividend',
				paid_on: '2025-04-01',
				gross_amount: 1025,
				foreign_tax: 150,
				withholding_tax: 0,
				fx: {
					rate_date: '2025-04-01',
					kind: 'ttm',
					source: 'mufg-ttm',
					numerator: 14720,
					denominator: 100,
					rounding: 'floor'
				}
			}
		});
	});
});

describe('buildRsuVestRequest', () => {
	it('USD は給与算入額用と取得費用用の FX を両方要求する', () => {
		const draft = {
			...defaultRsuDraft(),
			account_id: '1',
			instrument_id: '3',
			vested_on: '2025-05-01',
			shares: '10',
			fair_value: '25000',
			gross_amount: '250000',
			fx: {
				rate_date: '2025-05-01',
				kind: 'ttm' as const,
				source: 'mufg-ttm',
				numerator: '14500',
				denominator: '100',
				rounding: 'floor' as const
			}
		};
		expect(defaultRsuDraft().fx.kind).toBe('ttm');
		expect(defaultRsuDraft().cost_fx.kind).toBe('tts');
		expect(buildRsuVestRequest(draft, 'USD')).toEqual({
			ok: false,
			message: '取得費用用の円換算レートのレート日を入力してください'
		});
		expect(
			buildRsuVestRequest(
				{
					...draft,
					cost_fx: {
						rate_date: '2025-05-01',
						kind: 'tts',
						source: 'mufg-tts',
						numerator: '14520',
						denominator: '100',
						rounding: 'floor'
					}
				},
				'USD'
			)
		).toEqual({
			ok: true,
			input: {
				account_id: 1,
				instrument_id: 3,
				vested_on: '2025-05-01',
				shares: 10,
				fair_value: 25000,
				gross_amount: 250000,
				foreign_tax: 0,
				fx: {
					rate_date: '2025-05-01',
					kind: 'ttm',
					source: 'mufg-ttm',
					numerator: 14500,
					denominator: 100,
					rounding: 'floor'
				},
				cost_fx: {
					rate_date: '2025-05-01',
					kind: 'tts',
					source: 'mufg-tts',
					numerator: 14520,
					denominator: 100,
					rounding: 'floor'
				}
			}
		});
	});
});

describe('buildLossCarryover / buildForeignTaxCarryover', () => {
	it('年と金額を整数へ変換する', () => {
		expect(buildLossCarryover({ year: '2023', amount: '100,000' })).toEqual({
			ok: true,
			year: 2023,
			input: { amount: 100000 }
		});
		expect(buildLossCarryover({ year: '', amount: '1' })).toEqual({
			ok: false,
			message: '年を整数で入力してください'
		});
		expect(
			buildForeignTaxCarryover({
				year: '2024',
				excess: '1000',
				income_margin: '',
				prefectural_margin: '200',
				municipal_margin: '300'
			})
		).toEqual({
			ok: true,
			year: 2024,
			input: { excess: 1000, income_margin: 0, prefectural_margin: 200, municipal_margin: 300 }
		});
	});
});
