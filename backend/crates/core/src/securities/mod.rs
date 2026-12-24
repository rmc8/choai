//! 証券台帳（口座・銘柄・取引・収益・RSU 受給）の記録と円換算。
//!
//! 税額計算・申告要否の判定は含めない（第 2 ゲート）。
//! 金額は [`crate::FxAmount`]（最小通貨単位）と [`crate::Yen`]、レートは
//! [`crate::fx`] の規則で選んだものを [`FxConversion`] として記録に固定する。

mod fx;
mod income;
mod rsu;
mod transaction;
mod types;
mod verify;

pub use fx::{FxConversion, to_yen};
pub use income::{NewSecuritiesIncome, SecuritiesIncome};
pub use rsu::{NewRsuVest, RsuVest};
pub use transaction::{NewSecuritiesTransaction, SecuritiesTransaction};
pub use types::{
    AccountKind, IncomeKind, InstrumentKind, NewSecuritiesAccount, NewSecuritiesInstrument,
    SecuritiesAccount, SecuritiesInstrument, TransactionKind, validate_account,
    validate_instrument,
};
pub use verify::verify_securities_records;

use crate::Currency;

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
    /// V1 は TTM 以外のレート種別に対応しない。
    #[error("レート種別は TTM のみ対応しています: {0}")]
    UnsupportedRateKind(&'static str),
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
}
