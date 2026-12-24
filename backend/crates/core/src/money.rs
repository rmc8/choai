use serde::{Deserialize, Serialize};

use crate::KernelError;

/// 円単位の金額。
///
/// 浮動小数点は使わない。負値は集計結果（損失・負の差引など）として許容する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Yen(i64);

impl Yen {
    /// 0 円。
    pub const ZERO: Self = Self(0);

    /// 円単位の整数から作る。
    #[must_use]
    pub const fn new(amount: i64) -> Self {
        Self(amount)
    }

    /// 円単位の整数として取り出す。
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        self.0
    }

    /// 検査付きの加算。
    ///
    /// # Errors
    ///
    /// `i64` の範囲を超えたとき [`KernelError::Overflow`] を返す。
    pub fn checked_add(self, other: Self) -> Result<Self, KernelError> {
        self.0
            .checked_add(other.0)
            .map(Self::new)
            .ok_or(KernelError::Overflow)
    }

    /// 検査付きの減算。
    ///
    /// # Errors
    ///
    /// `i64` の範囲を超えたとき [`KernelError::Overflow`] を返す。
    pub fn checked_sub(self, other: Self) -> Result<Self, KernelError> {
        self.0
            .checked_sub(other.0)
            .map(Self::new)
            .ok_or(KernelError::Overflow)
    }

    /// 検査付きの合計。空の列なら [`Yen::ZERO`] を返す。
    ///
    /// # Errors
    ///
    /// 途中の合計が `i64` の範囲を超えたら [`KernelError::Overflow`] を返す。
    pub fn checked_sum(values: impl IntoIterator<Item = Self>) -> Result<Self, KernelError> {
        values.into_iter().try_fold(Self::ZERO, Yen::checked_add)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_add_returns_overflow_at_i64_max() {
        let err = Yen::new(i64::MAX).checked_add(Yen::new(1)).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn checked_add_sums_values() {
        let sum = Yen::new(1_200).checked_add(Yen::new(300)).unwrap();
        assert_eq!(sum, Yen::new(1_500));
    }

    #[test]
    fn checked_sub_returns_overflow_at_i64_min() {
        let err = Yen::new(i64::MIN).checked_sub(Yen::new(1)).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn checked_sum_returns_zero_for_empty_iterator() {
        let sum = Yen::checked_sum(std::iter::empty()).unwrap();
        assert_eq!(sum, Yen::ZERO);
    }

    #[test]
    fn checked_sum_sums_all_values() {
        let sum = Yen::checked_sum([Yen::new(100), Yen::new(-30), Yen::new(5)]).unwrap();
        assert_eq!(sum, Yen::new(75));
    }

    #[test]
    fn checked_sum_returns_overflow_when_total_exceeds_i64() {
        let err = Yen::checked_sum([Yen::new(i64::MAX), Yen::new(1)]).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn serde_roundtrips_yen_as_integer() {
        let yen = Yen::new(-1_234);
        let json = serde_json::to_string(&yen).unwrap();
        let back: Yen = serde_json::from_str(&json).unwrap();
        assert_eq!(back, yen);
    }

    #[test]
    fn serde_serializes_yen_as_integer_text() {
        let json = serde_json::to_string(&Yen::new(-1_234)).unwrap();
        assert_eq!(json, "-1234");
    }

    #[test]
    fn serde_rejects_yen_from_decimal() {
        assert!(serde_json::from_str::<Yen>("100.5").is_err());
    }
}
