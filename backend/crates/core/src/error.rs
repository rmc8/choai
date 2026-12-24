use crate::currency::Currency;

/// `choai-core` の操作が失敗した理由。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum KernelError {
    /// 計算結果が `i64` の範囲を超えた。
    #[error("金額の計算が i64 の範囲を超えました")]
    Overflow,
    /// ISO 8601 の日付（`YYYY-MM-DD`）として形式または暦が不正。
    #[error("日付が不正です: {0}")]
    InvalidDate(String),
    /// 端数処理の単位が正の整数でない。
    #[error("単位は正の整数でなければなりません: {0}")]
    InvalidUnit(i64),
    /// 整数比の分母が正の整数でない。
    #[error("分母は正の整数でなければなりません: {0}")]
    InvalidDenominator(i64),
    /// 会計年が 1..=9999 の範囲外。
    #[error("会計年は 1..=9999 の範囲でなければなりません: {0}")]
    InvalidTaxYear(i32),
    /// 為替レートの定義が不正（分子・分母が正でない、または base と quote が同じ）。
    #[error(
        "為替レートが不正です（{reason}）: base={base}, quote={quote}, numerator={numerator}, denominator={denominator}"
    )]
    InvalidRate {
        /// 不正の理由。
        reason: &'static str,
        /// レートの base 通貨。
        base: Currency,
        /// レートの quote 通貨。
        quote: Currency,
        /// レートの分子。
        numerator: i64,
        /// レートの分母。
        denominator: i64,
    },
    /// 演算・換算の通貨が一致しない。
    #[error("通貨が一致しません: expected {expected}, actual {actual}")]
    CurrencyMismatch {
        /// 期待した通貨。
        expected: Currency,
        /// 実際の通貨。
        actual: Currency,
    },
}
