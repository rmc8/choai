//! 為替レートの型・選択・円換算・正規化 CSV。
//!
//! V1 の通貨ペアは USD / JPY（1 USD = N JPY）、レート種別は TTM / TTS / TTB。
//! レートは正確な有理数（`numerator / denominator`）で扱い、浮動小数点を使わない。

mod convert;
mod csv;
mod rate;
mod select;

pub use convert::{convert_to_jpy, ttm_from_tts_ttb};
pub use csv::{RateCsvRow, parse_rates_csv};
pub use rate::{FxRate, FxRounding, NewFxRate, RateKind, RateOrigin};
pub use select::{RateRequest, RateSelection, select_rate};

use crate::{Currency, IsoDate, KernelError};

/// `fx` のエラー。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum FxError {
    /// `kernel` のエラー（通貨不一致・オーバーフロー・日付不正など）。
    #[error(transparent)]
    Kernel(#[from] KernelError),
    /// V1 では扱えない通貨ペア。
    #[error("V1 は USD/JPY のみ扱えます: base={base}, quote={quote}")]
    UnsupportedPair {
        /// レートの base 通貨。
        base: Currency,
        /// レートの quote 通貨。
        quote: Currency,
    },
    /// 出所の識別子が規則に合わない。
    #[error("為替レートの出所が不正です: {0:?}")]
    InvalidSource(String),
    /// 要求日以前に該当するレートがない。
    #[error("{source_id} の {kind:?} レートが {requested_date} 以前にありません")]
    RateNotFound {
        /// 要求した日付。
        requested_date: IsoDate,
        /// 要求したレート種別。
        kind: RateKind,
        /// 要求した出所。
        source_id: String,
    },
    /// 同日に同じ種別・出所のレートが複数ある。
    #[error("{rate_date} の {source_id} {kind:?} レートが複数あります")]
    AmbiguousRate {
        /// 重複した日付。
        rate_date: IsoDate,
        /// レート種別。
        kind: RateKind,
        /// 出所。
        source_id: String,
    },
    /// TTS/TTB の組み合わせが同一レートのものではない。
    #[error("レートのメタデータが一致しません: {0}")]
    MismatchedMetadata(String),
    /// 正規化 CSV の解析エラー（`line` は 1 始まり）。
    #[error("CSV {line} 行目: {message}")]
    Csv {
        /// 1 始まりの行番号。
        line: usize,
        /// エラー内容。
        message: String,
    },
}
