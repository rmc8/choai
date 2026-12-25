//! 証券台帳（口座・銘柄・取引・収益・RSU 受給）の記録と円換算、譲渡所得等の計算。
//!
//! 税額計算・損益通算・繰越控除・外国税額控除・申告書欄マッピングは含めない
//! （第 2b–2d ゲート）。
//! 金額は [`crate::FxAmount`]（最小通貨単位）と [`crate::Yen`]、レートは
//! [`crate::fx`] の規則で選んだものを [`FxConversion`] として記録に固定する。
//! 外貨の換算レート種別は記録種別ごとに決まる（[`RecordKind`]・[`allowed_rate_kinds`]）。

mod disposal;
mod dividend;
mod fx;
mod income;
mod rsu;
mod transaction;
mod types;
mod verify;

pub use disposal::{
    AccountReporting, DisposalGroup, DisposalRules, DisposalTaxInput, DisposalTaxResult,
    calculate_disposal_tax, disposal_rules,
};
pub use dividend::{
    CarryoverLoss, CarryoverUsed, DividendBreakdown, DividendGroup, DividendTaxation,
    DividendTaxationEntry, DividendTaxationMethod, ListedSecuritiesTaxInput,
    ListedSecuritiesTaxResult, calculate_listed_securities_tax,
};
pub use fx::{FxConversion, RecordKind, allowed_rate_kinds, to_yen};
pub use income::{NewSecuritiesIncome, SecuritiesIncome};
pub use rsu::{NewRsuVest, RsuVest};
pub use transaction::{NewSecuritiesTransaction, SecuritiesTransaction};
pub use types::{
    AccountKind, IncomeKind, InstrumentKind, NewSecuritiesAccount, NewSecuritiesInstrument,
    SecuritiesAccount, SecuritiesInstrument, TransactionKind, validate_account,
    validate_instrument,
};
pub use verify::verify_securities_records;

use crate::{Currency, IsoDate};

/// `securities` のエラー。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SecuritiesError {
    /// `kernel` のエラー（通貨不一致・オーバーフロー・不正なレートなど）。
    #[error(transparent)]
    Kernel(#[from] crate::KernelError),
    /// 口座名が空（空白のみ）または 64 文字を超える。
    #[error("口座名が不正です: {0:?}")]
    InvalidAccountName(String),
    /// 証券会社名が空（空白のみ）または 64 文字を超える。
    #[error("証券会社名が不正です: {0:?}")]
    InvalidBroker(String),
    /// 銘柄コードが空・空白を含む・32 文字を超える。
    #[error("銘柄コードが不正です: {0:?}")]
    InvalidSymbol(String),
    /// 銘柄名が空（空白のみ）または 128 文字を超える。
    #[error("銘柄名が不正です: {0:?}")]
    InvalidInstrumentName(String),
    /// 銘柄区分と通貨の組合せが V1 で扱えない。
    #[error("銘柄区分 {kind} に通貨 {currency} は使えません")]
    UnsupportedInstrumentCurrency {
        /// 銘柄区分の `snake_case` 表現。
        kind: &'static str,
        /// 指定された通貨。
        currency: Currency,
    },
    /// 数量が正でない。
    #[error("数量が不正です: {0}")]
    InvalidQuantity(i64),
    /// 金額が正でない。
    #[error("{field} は正でなければなりません: {value}")]
    NonPositiveAmount {
        /// フィールド名。
        field: &'static str,
        /// 指定された値（最小通貨単位）。
        value: i64,
    },
    /// 金額が負。
    #[error("{field} は負にできません: {value}")]
    NegativeAmount {
        /// フィールド名。
        field: &'static str,
        /// 指定された値（最小通貨単位または円）。
        value: i64,
    },
    /// 通貨が一致しない。
    #[error("通貨が一致しません: expected {expected}, actual {actual}")]
    CurrencyMismatch {
        /// 期待した通貨。
        expected: Currency,
        /// 実際の通貨。
        actual: Currency,
    },
    /// 外貨建ての記録に為替レートがない。
    #[error("外貨建ての記録には為替レートが必要です: {0}")]
    RateRequired(Currency),
    /// 円建ての記録に為替レートが指定された。
    #[error("円建ての記録に為替レートは指定できません")]
    RateNotAllowed,
    /// TTM のみを受け付ける検証で他のレート種別が指定された。
    #[error("レート種別は TTM のみ対応しています: {0}")]
    UnsupportedRateKind(&'static str),
    /// 記録種別に許されないレート種別が指定された。
    #[error("{record} にレート種別 {kind} は使えません")]
    RateKindNotAllowed {
        /// 記録種別の `snake_case` 表現（`buy` / `sell` / `redemption` / `income` /
        /// `rsu_salary` / `rsu_cost`）。
        record: &'static str,
        /// レート種別（`ttm` / `tts` / `ttb`）。
        kind: &'static str,
    },
    /// 外貨建ての取引に約定日がない。
    #[error("外貨建ての取引には約定日が必要です")]
    ContractDateRequired,
    /// 円建ての取引に約定日が指定された。
    #[error("円建ての取引に約定日は指定できません")]
    ContractDateNotAllowed,
    /// 約定日が受渡日より後。
    #[error("約定日 {contract_date} が受渡日 {trade_date} より後です")]
    ContractDateAfterTradeDate {
        /// 約定日。
        contract_date: IsoDate,
        /// 受渡日。
        trade_date: IsoDate,
    },
    /// 外貨建ての RSU に取得費の為替レートがない。
    #[error("外貨建ての RSU には取得費の為替レートが必要です")]
    RsuCostRateRequired,
    /// レートの出所が規則に合わない。
    #[error("レートの出所が不正です: {0:?}")]
    InvalidRateSource(String),
    /// 銘柄区分と収益区分の組合せが許されない。
    #[error("銘柄区分 {instrument} に収益区分 {income} は使えません")]
    IncomeKindNotAllowed {
        /// 銘柄区分の `snake_case` 表現。
        instrument: &'static str,
        /// 収益区分の `snake_case` 表現。
        income: &'static str,
    },
    /// 外国源泉税を外国上場株式等以外に指定した。
    #[error("外国源泉税は外国上場株式等のみに指定できます: {0}")]
    ForeignTaxNotAllowed(&'static str),
    /// 外国源泉税が元通貨額を超える。
    #[error("外国源泉税が元通貨額を超えています: tax={tax}, gross={gross}")]
    ForeignTaxExceedsGross {
        /// 外国源泉税（最小通貨単位）。
        tax: i64,
        /// 元通貨額（最小通貨単位）。
        gross: i64,
    },
    /// 口座区分と記録の組合せでは源泉徴収税額を指定できない。
    #[error("口座区分 {account} と {record} の組合せでは源泉徴収税額を指定できません")]
    WithholdingNotAllowed {
        /// 記録の種別（`securities_transaction` / `securities_income`）。
        record: &'static str,
        /// 口座区分の `snake_case` 表現。
        account: &'static str,
    },
    /// 元本払戻金（特別分配金）に源泉徴収税額・外国源泉税が指定された。
    #[error("元本払戻金（特別分配金）に源泉徴収税額・外国源泉税は指定できません")]
    SpecialReturnWithTax,
    /// RSU を上場株式等以外の銘柄で記録した。
    #[error("RSU は上場株式等（国内・外国）でのみ記録できます: {0}")]
    RsuInstrumentNotAllowed(&'static str),
    /// メモが 256 文字を超える。
    #[error("メモが長すぎます（最大 256 文字）")]
    MemoTooLong,
    /// 譲渡所得等の計算で銘柄が入力に存在しない。
    #[error("銘柄が存在しません: instrument_id={instrument_id}")]
    UnknownInstrument {
        /// 銘柄 ID。
        instrument_id: i64,
    },
    /// 譲渡所得等の計算で口座が入力に存在しない。
    #[error("口座が存在しません: account_id={account_id}")]
    UnknownAccount {
        /// 口座 ID。
        account_id: i64,
    },
    /// 譲渡所得等の計算で未対応の年分が指定された。
    #[error("年分は令和7年分・令和8年分（2025・2026）のみ対応しています: {0}")]
    UnsupportedTaxYear(i32),
    /// 申告不要を指定できるのは特定口座（源泉徴収あり）のみ。
    #[error("口座 {account_id}（{account_kind}）は申告不要にできません")]
    OmitNotAllowed {
        /// 口座 ID。
        account_id: i64,
        /// 口座区分の `snake_case` 表現。
        account_kind: &'static str,
    },
    /// 同じ口座に複数の申告区分が指定された。
    #[error("口座 {account_id} の申告区分が重複しています")]
    DuplicateReporting {
        /// 口座 ID。
        account_id: i64,
    },
    /// 売却・償還の数量が保有数量を超える。
    #[error(
        "数量が不足します: account_id={account_id}, instrument_id={instrument_id}, requested={requested}, held={held}"
    )]
    InsufficientQuantity {
        /// 口座 ID。
        account_id: i64,
        /// 銘柄 ID。
        instrument_id: i64,
        /// 売却・償還の数量。
        requested: i64,
        /// 売却時点の保有数量。
        held: i64,
    },
    /// 繰越損失の年が対象年分の前年以前 3 年内にない。
    #[error("繰越損失の年 {year} は年分 {tax_year} の前年以前 3 年内にありません")]
    CarryoverOutOfRange {
        /// 指定された損失発生年。
        year: i32,
        /// 対象年分。
        tax_year: i32,
    },
    /// 同じ年の繰越損失が重複している。
    #[error("繰越損失の年が重複しています: {0}")]
    DuplicateCarryover(i32),
    /// 繰越損失の金額が正でない。
    #[error("繰越損失の金額が不正です: year={year}, amount={amount}")]
    NonPositiveCarryoverAmount {
        /// 損失発生年。
        year: i32,
        /// 指定された金額。
        amount: i64,
    },
    /// 同じ口座の配当等の課税方法が重複している。
    #[error("口座 {account_id} の配当等の課税方法が重複しています")]
    DuplicateDividendTaxation {
        /// 口座 ID。
        account_id: i64,
    },
    /// 申告対象の譲渡損失がある特定口座（源泉徴収あり）の配当等を申告不要にした。
    #[error("口座 {account_id} は申告対象の譲渡損失があるため、配当等を申告不要にできません")]
    OmitNotAllowedWithReportedLoss {
        /// 口座 ID。
        account_id: i64,
    },
}
