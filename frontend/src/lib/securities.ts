import type {
	AccountKind,
	Currency,
	ForeignTaxCarryoverInput,
	FxConversion,
	FxRounding,
	IncomeKind,
	InstrumentKind,
	LossCarryoverInput,
	NewRsuVest,
	NewSecuritiesAccount,
	NewSecuritiesIncome,
	NewSecuritiesInstrument,
	NewSecuritiesTransaction,
	RateKind,
	TransactionKind
} from '#lib/api/types';
import {
	parseAmountField,
	parseAmounts,
	parseIntegerField,
	parseOptionalAmountField,
	type BuildResult
} from '#lib/amounts';
import { formatYen } from '#lib/format';

export type SecuritiesTab =
	| 'accounts'
	| 'instruments'
	| 'transactions'
	| 'income'
	| 'rsu'
	| 'carryovers';

export const SECURITIES_TABS: readonly { value: SecuritiesTab; label: string }[] = [
	{ value: 'accounts', label: '口座' },
	{ value: 'instruments', label: '銘柄' },
	{ value: 'transactions', label: '取引' },
	{ value: 'income', label: '収益' },
	{ value: 'rsu', label: 'RSU' },
	{ value: 'carryovers', label: '繰越' }
];

export function isSecuritiesTab(value: string | null | undefined): value is SecuritiesTab {
	return SECURITIES_TABS.some((item) => item.value === value);
}

export const ACCOUNT_KIND_OPTIONS: readonly { value: AccountKind; label: string }[] = [
	{ value: 'general', label: '一般' },
	{ value: 'specified_withholding', label: '特定（源泉徴収あり）' },
	{ value: 'specified_no_withholding', label: '特定（源泉徴収なし）' },
	{ value: 'nisa', label: 'NISA' }
];

export const INSTRUMENT_KIND_OPTIONS: readonly { value: InstrumentKind; label: string }[] = [
	{ value: 'listed_stock', label: '国内上場株式等' },
	{ value: 'foreign_listed_stock', label: '外国上場株式等' },
	{ value: 'mutual_fund', label: '公募株式投資信託' },
	{ value: 'mmf', label: 'MMF' }
];

export const CURRENCY_OPTIONS: readonly { value: Currency; label: string }[] = [
	{ value: 'JPY', label: 'JPY' },
	{ value: 'USD', label: 'USD' }
];

export const TRANSACTION_KIND_OPTIONS: readonly { value: TransactionKind; label: string }[] = [
	{ value: 'buy', label: '買付' },
	{ value: 'sell', label: '売却' },
	{ value: 'redemption', label: '償還' }
];

export const INCOME_KIND_OPTIONS: readonly { value: IncomeKind; label: string }[] = [
	{ value: 'dividend', label: '配当金' },
	{ value: 'fund_distribution', label: '普通分配金' },
	{ value: 'special_return', label: '元本払戻金（特別分配金）' },
	{ value: 'interest', label: '利子' }
];

export const RATE_KIND_OPTIONS: readonly { value: RateKind; label: string }[] = [
	{ value: 'ttm', label: '仲値（TTM）' },
	{ value: 'tts', label: '電信売相場（TTS）' },
	{ value: 'ttb', label: '電信買相場（TTB）' }
];

export const FX_ROUNDING_OPTIONS: readonly { value: FxRounding; label: string }[] = [
	{ value: 'floor', label: '切り捨て' },
	{ value: 'ceil', label: '切り上げ' }
];

function optionLabel<T extends string>(
	options: readonly { value: T; label: string }[],
	value: T
): string {
	return options.find((item) => item.value === value)?.label ?? value;
}

export function formatAccountKind(kind: AccountKind): string {
	return optionLabel(ACCOUNT_KIND_OPTIONS, kind);
}

export function formatInstrumentKind(kind: InstrumentKind): string {
	return optionLabel(INSTRUMENT_KIND_OPTIONS, kind);
}

export function formatTransactionKind(kind: TransactionKind): string {
	return optionLabel(TRANSACTION_KIND_OPTIONS, kind);
}

export function formatIncomeKind(kind: IncomeKind): string {
	return optionLabel(INCOME_KIND_OPTIONS, kind);
}

const wholeFormatter = new Intl.NumberFormat('ja-JP');

/** 金額を表示する（JPY は円、USD はセント 2 桁＋USD）。 */
export function formatMinorUnits(amount: number, currency: Currency): string {
	if (currency === 'JPY') return `${formatYen(amount)} 円`;
	const sign = amount < 0 ? '-' : '';
	const absolute = Math.abs(amount);
	const whole = Math.trunc(absolute / 100);
	const cents = absolute % 100;
	return `${sign}${wholeFormatter.format(whole)}.${String(cents).padStart(2, '0')} USD`;
}

export function formatQuantity(value: number): string {
	return wholeFormatter.format(value);
}

// ---- 口座・銘柄 ----

export interface AccountDraft {
	name: string;
	broker: string;
	kind: AccountKind;
}

export function defaultAccountDraft(): AccountDraft {
	return { name: '', broker: '', kind: 'general' };
}

export function buildAccountInput(draft: AccountDraft): BuildResult<NewSecuritiesAccount> {
	const name = draft.name.trim();
	if (name === '') return { ok: false, message: '口座名を入力してください' };
	const broker = draft.broker.trim();
	if (broker === '') return { ok: false, message: '証券会社を入力してください' };
	return { ok: true, input: { name, broker, kind: draft.kind } };
}

export interface InstrumentDraft {
	symbol: string;
	name: string;
	kind: InstrumentKind;
	currency: Currency;
}

export function defaultInstrumentDraft(): InstrumentDraft {
	return { symbol: '', name: '', kind: 'listed_stock', currency: 'JPY' };
}

export function buildInstrumentInput(draft: InstrumentDraft): BuildResult<NewSecuritiesInstrument> {
	const symbol = draft.symbol.trim();
	if (symbol === '') return { ok: false, message: '銘柄コードを入力してください' };
	const name = draft.name.trim();
	if (name === '') return { ok: false, message: '銘柄名を入力してください' };
	return { ok: true, input: { symbol, name, kind: draft.kind, currency: draft.currency } };
}

// ---- 為替スナップショット ----

export interface FxDraft {
	rate_date: string;
	kind: RateKind;
	source: string;
	numerator: string;
	denominator: string;
	rounding: FxRounding;
}

export function defaultFxDraft(kind: RateKind = 'ttm'): FxDraft {
	return {
		rate_date: '',
		kind,
		source: '',
		numerator: '',
		denominator: '100',
		rounding: 'floor'
	};
}

/** 取引区分から既定のレート種別を返す（買付は TTS、売却・償還は TTB）。 */
export function defaultRateKindForTransaction(kind: TransactionKind): RateKind {
	return kind === 'buy' ? 'tts' : 'ttb';
}

function requireDate(
	label: string,
	value: string
): { ok: true; value: string } | { ok: false; message: string } {
	const text = value.trim();
	if (text === '') return { ok: false, message: `${label}を入力してください` };
	return { ok: true, value: text };
}

function buildRequiredFx(
	prefix: string,
	draft: FxDraft
): { ok: true; value: FxConversion } | { ok: false; message: string } {
	const rateDate = requireDate(`${prefix}のレート日`, draft.rate_date);
	if (!rateDate.ok) return rateDate;
	const source = draft.source.trim();
	if (source === '') return { ok: false, message: `${prefix}のレート出所を入力してください` };
	const numerator = parseIntegerField(`${prefix}の分子`, draft.numerator);
	if (!numerator.ok) return numerator;
	if (numerator.value <= 0) {
		return { ok: false, message: `${prefix}の分子は 1 以上の整数で入力してください` };
	}
	const denominator = parseIntegerField(`${prefix}の分母`, draft.denominator);
	if (!denominator.ok) return denominator;
	if (denominator.value <= 0) {
		return { ok: false, message: `${prefix}の分母は 1 以上の整数で入力してください` };
	}
	return {
		ok: true,
		value: {
			rate_date: rateDate.value,
			kind: draft.kind,
			source,
			numerator: numerator.value,
			denominator: denominator.value,
			rounding: draft.rounding
		}
	};
}

function optionalMemo(memo: string): string | undefined {
	const text = memo.trim();
	return text === '' ? undefined : text;
}

function requireSelection(
	label: string,
	value: string
): { ok: true; value: number } | { ok: false; message: string } {
	if (value.trim() === '') return { ok: false, message: `${label}を選択してください` };
	return parseIntegerField(label, value);
}

// ---- 取引 ----

export interface TransactionDraft {
	account_id: string;
	instrument_id: string;
	kind: TransactionKind;
	trade_date: string;
	quantity: string;
	price: string;
	gross_amount: string;
	fee: string;
	contract_date: string;
	withholding_tax: string;
	memo: string;
	fx: FxDraft;
}

export function defaultTransactionDraft(): TransactionDraft {
	return {
		account_id: '',
		instrument_id: '',
		kind: 'buy',
		trade_date: '',
		quantity: '',
		price: '',
		gross_amount: '',
		fee: '',
		contract_date: '',
		withholding_tax: '',
		memo: '',
		fx: defaultFxDraft('tts')
	};
}

/** フォームの下書きを `POST /v1/securities/transactions` のペイロードへ変換する。 */
export function buildTransactionRequest(
	draft: TransactionDraft,
	currency: Currency
): BuildResult<NewSecuritiesTransaction> {
	const account = requireSelection('口座', draft.account_id);
	if (!account.ok) return account;
	const instrument = requireSelection('銘柄', draft.instrument_id);
	if (!instrument.ok) return instrument;
	const tradeDate = requireDate('受渡日', draft.trade_date);
	if (!tradeDate.ok) return tradeDate;
	const quantity = parseIntegerField('数量', draft.quantity);
	if (!quantity.ok) return quantity;
	const price = parseOptionalAmountField('単価', draft.price);
	if (!price.ok) return price;
	const gross = parseAmountField('元通貨額', draft.gross_amount);
	if (!gross.ok) return gross;
	const fee = parseAmountField('手数料', draft.fee);
	if (!fee.ok) return fee;
	const withholding = parseAmountField('源泉徴収税額', draft.withholding_tax);
	if (!withholding.ok) return withholding;

	let contractDate: string | undefined;
	let fx: FxConversion | undefined;
	if (currency === 'USD') {
		const contract = requireDate('約定日', draft.contract_date);
		if (!contract.ok) return contract;
		contractDate = contract.value;
		const builtFx = buildRequiredFx('円換算レート', draft.fx);
		if (!builtFx.ok) return builtFx;
		fx = builtFx.value;
	}

	const input: NewSecuritiesTransaction = {
		account_id: account.value,
		instrument_id: instrument.value,
		kind: draft.kind,
		trade_date: tradeDate.value,
		quantity: quantity.value,
		gross_amount: gross.value,
		fee: fee.value,
		withholding_tax: withholding.value
	};
	if (price.value !== undefined) input.price = price.value;
	if (contractDate !== undefined) input.contract_date = contractDate;
	if (fx !== undefined) input.fx = fx;
	const memo = optionalMemo(draft.memo);
	if (memo !== undefined) input.memo = memo;
	return { ok: true, input };
}

// ---- 収益 ----

export interface IncomeDraft {
	account_id: string;
	instrument_id: string;
	kind: IncomeKind;
	paid_on: string;
	gross_amount: string;
	foreign_tax: string;
	withholding_tax: string;
	memo: string;
	fx: FxDraft;
}

export function defaultIncomeDraft(): IncomeDraft {
	return {
		account_id: '',
		instrument_id: '',
		kind: 'dividend',
		paid_on: '',
		gross_amount: '',
		foreign_tax: '',
		withholding_tax: '',
		memo: '',
		fx: defaultFxDraft('ttm')
	};
}

/** フォームの下書きを `POST /v1/securities/income` のペイロードへ変換する。 */
export function buildIncomeRequest(
	draft: IncomeDraft,
	currency: Currency
): BuildResult<NewSecuritiesIncome> {
	const account = requireSelection('口座', draft.account_id);
	if (!account.ok) return account;
	const instrument = requireSelection('銘柄', draft.instrument_id);
	if (!instrument.ok) return instrument;
	const paidOn = requireDate('支払日', draft.paid_on);
	if (!paidOn.ok) return paidOn;
	const gross = parseAmountField('元通貨額', draft.gross_amount);
	if (!gross.ok) return gross;
	const foreignTax = parseAmountField('外国源泉税額', draft.foreign_tax);
	if (!foreignTax.ok) return foreignTax;
	const withholding = parseAmountField('国内源泉徴収税額', draft.withholding_tax);
	if (!withholding.ok) return withholding;

	let fx: FxConversion | undefined;
	if (currency === 'USD') {
		const builtFx = buildRequiredFx('円換算レート', draft.fx);
		if (!builtFx.ok) return builtFx;
		fx = builtFx.value;
	}

	const input: NewSecuritiesIncome = {
		account_id: account.value,
		instrument_id: instrument.value,
		kind: draft.kind,
		paid_on: paidOn.value,
		gross_amount: gross.value,
		foreign_tax: foreignTax.value,
		withholding_tax: withholding.value
	};
	if (fx !== undefined) input.fx = fx;
	const memo = optionalMemo(draft.memo);
	if (memo !== undefined) input.memo = memo;
	return { ok: true, input };
}

// ---- RSU 受給 ----

export interface RsuDraft {
	account_id: string;
	instrument_id: string;
	vested_on: string;
	shares: string;
	fair_value: string;
	gross_amount: string;
	foreign_tax: string;
	memo: string;
	fx: FxDraft;
	cost_fx: FxDraft;
}

export function defaultRsuDraft(): RsuDraft {
	return {
		account_id: '',
		instrument_id: '',
		vested_on: '',
		shares: '',
		fair_value: '',
		gross_amount: '',
		foreign_tax: '',
		memo: '',
		fx: defaultFxDraft('ttm'),
		cost_fx: defaultFxDraft('tts')
	};
}

/** フォームの下書きを `POST /v1/securities/rsu-vests` のペイロードへ変換する。 */
export function buildRsuVestRequest(
	draft: RsuDraft,
	currency: Currency
): BuildResult<NewRsuVest> {
	const account = requireSelection('口座', draft.account_id);
	if (!account.ok) return account;
	const instrument = requireSelection('銘柄', draft.instrument_id);
	if (!instrument.ok) return instrument;
	const vestedOn = requireDate('権利確定日', draft.vested_on);
	if (!vestedOn.ok) return vestedOn;
	const shares = parseIntegerField('株数', draft.shares);
	if (!shares.ok) return shares;
	const fairValue = parseOptionalAmountField('時価（1 株当たり）', draft.fair_value);
	if (!fairValue.ok) return fairValue;
	const gross = parseAmountField('時価総額', draft.gross_amount);
	if (!gross.ok) return gross;
	const foreignTax = parseAmountField('外国源泉税額', draft.foreign_tax);
	if (!foreignTax.ok) return foreignTax;

	let fx: FxConversion | undefined;
	let costFx: FxConversion | undefined;
	if (currency === 'USD') {
		const salaryFx = buildRequiredFx('給与算入額用の円換算レート', draft.fx);
		if (!salaryFx.ok) return salaryFx;
		fx = salaryFx.value;
		const costRate = buildRequiredFx('取得費用用の円換算レート', draft.cost_fx);
		if (!costRate.ok) return costRate;
		costFx = costRate.value;
	}

	const input: NewRsuVest = {
		account_id: account.value,
		instrument_id: instrument.value,
		vested_on: vestedOn.value,
		shares: shares.value,
		gross_amount: gross.value,
		foreign_tax: foreignTax.value
	};
	if (fairValue.value !== undefined) input.fair_value = fairValue.value;
	if (fx !== undefined) input.fx = fx;
	if (costFx !== undefined) input.cost_fx = costFx;
	const memo = optionalMemo(draft.memo);
	if (memo !== undefined) input.memo = memo;
	return { ok: true, input };
}

// ---- 繰越 ----

export type YearBuildResult<T> =
	| { ok: true; year: number; input: T }
	| { ok: false; message: string };

export interface LossCarryoverDraft {
	year: string;
	amount: string;
}

export function defaultLossCarryoverDraft(): LossCarryoverDraft {
	return { year: '', amount: '' };
}

export function buildLossCarryover(draft: LossCarryoverDraft): YearBuildResult<LossCarryoverInput> {
	const year = parseIntegerField('年', draft.year);
	if (!year.ok) return year;
	const amount = parseAmountField('未控除残高', draft.amount);
	if (!amount.ok) return amount;
	return { ok: true, year: year.value, input: { amount: amount.value } };
}

export interface ForeignTaxCarryoverDraft {
	year: string;
	excess: string;
	income_margin: string;
	prefectural_margin: string;
	municipal_margin: string;
}

export function defaultForeignTaxCarryoverDraft(): ForeignTaxCarryoverDraft {
	return { year: '', excess: '', income_margin: '', prefectural_margin: '', municipal_margin: '' };
}

const FOREIGN_CARRYOVER_AMOUNT_LABELS = {
	excess: '控除限度超過額',
	income_margin: '所得税の控除余裕額',
	prefectural_margin: '道府県民税の控除余裕額',
	municipal_margin: '市町村民税の控除余裕額'
} as const;

export function buildForeignTaxCarryover(
	draft: ForeignTaxCarryoverDraft
): YearBuildResult<ForeignTaxCarryoverInput> {
	const year = parseIntegerField('年', draft.year);
	if (!year.ok) return year;
	const amounts = parseAmounts(FOREIGN_CARRYOVER_AMOUNT_LABELS, draft);
	if (!amounts.ok) return amounts;
	return { ok: true, year: year.value, input: amounts.values };
}
