use serde::{Deserialize, Serialize};

use crate::KernelError;

/// 会計年（西暦）。例: 2025 = 令和7年分。
///
/// 対応する年分かどうかの判定は `tax-calc` が持つ。この型は範囲の妥当性だけを見る。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TaxYear(i32);

impl TaxYear {
    /// 1..=9999 の範囲で作る。
    ///
    /// # Errors
    ///
    /// 範囲外のとき [`KernelError::InvalidTaxYear`] を返す。
    pub const fn new(year: i32) -> Result<Self, KernelError> {
        if year >= 1 && year <= 9999 {
            Ok(Self(year))
        } else {
            Err(KernelError::InvalidTaxYear(year))
        }
    }

    /// 西暦の年を返す。
    #[must_use]
    pub const fn year(self) -> i32 {
        self.0
    }

    /// 定数定義用の構築。範囲 1..=9999 は呼び出し側が保証する。
    pub(crate) const fn new_const(year: i32) -> Self {
        Self(year)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_accepts_lower_bound() {
        let year = TaxYear::new(1).unwrap();
        assert_eq!(year.year(), 1);
    }

    #[test]
    fn new_accepts_upper_bound() {
        let year = TaxYear::new(9_999).unwrap();
        assert_eq!(year.year(), 9_999);
    }

    #[test]
    fn new_rejects_zero() {
        let err = TaxYear::new(0).unwrap_err();
        assert_eq!(err, KernelError::InvalidTaxYear(0));
    }

    #[test]
    fn new_rejects_ten_thousand() {
        let err = TaxYear::new(10_000).unwrap_err();
        assert_eq!(err, KernelError::InvalidTaxYear(10_000));
    }

    #[test]
    fn serde_roundtrips_as_integer() {
        let year = TaxYear::new(2_025).unwrap();
        let json = serde_json::to_string(&year).unwrap();
        let back: TaxYear = serde_json::from_str(&json).unwrap();
        assert_eq!(back, year);
    }

    #[test]
    fn serde_serializes_as_integer_text() {
        let json = serde_json::to_string(&TaxYear::new(2_025).unwrap()).unwrap();
        assert_eq!(json, "2025");
    }
}
