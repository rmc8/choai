use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{KernelError, Yen};

/// 通貨。V1 は JPY と USD のみ。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Currency {
    /// 日本円（最小通貨単位は円、小数桁 0）。
    #[serde(rename = "JPY")]
    Jpy,
    /// 米ドル（最小通貨単位はセント、小数桁 2）。
    #[serde(rename = "USD")]
    Usd,
}

impl Currency {
    /// 最小通貨単位の小数桁数（JPY = 0, USD = 2）。
    #[must_use]
    pub const fn minor_unit_digits(self) -> u32 {
        match self {
            Self::Jpy => 0,
            Self::Usd => 2,
        }
    }

    /// ISO 4217 の通貨コード（`"JPY"` / `"USD"`）。
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::Jpy => "JPY",
            Self::Usd => "USD",
        }
    }

    /// 通貨コードから通貨を引く。未知のコードは `None`。
    #[must_use]
    pub fn parse_code(code: &str) -> Option<Self> {
        match code {
            "JPY" => Some(Self::Jpy),
            "USD" => Some(Self::Usd),
            _ => None,
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Jpy => "JPY",
            Self::Usd => "USD",
        })
    }
}

/// 外貨金額。最小通貨単位の整数（USD はセント）。
///
/// 負値は計算結果として許容する。異なる通貨の加減算は拒否する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FxAmount {
    currency: Currency,
    minor_units: i64,
}

impl FxAmount {
    /// 通貨と最小通貨単位の整数から作る。
    #[must_use]
    pub const fn new(currency: Currency, minor_units: i64) -> Self {
        Self {
            currency,
            minor_units,
        }
    }

    /// 通貨を返す。
    #[must_use]
    pub const fn currency(self) -> Currency {
        self.currency
    }

    /// 最小通貨単位の整数を返す。
    #[must_use]
    pub const fn minor_units(self) -> i64 {
        self.minor_units
    }

    /// 同じ通貨同士を加算する。
    ///
    /// # Errors
    ///
    /// - 通貨が異なるとき [`KernelError::CurrencyMismatch`]
    /// - `i64` の範囲を超えたとき [`KernelError::Overflow`]
    pub fn checked_add(self, other: Self) -> Result<Self, KernelError> {
        if self.currency != other.currency {
            return Err(KernelError::CurrencyMismatch {
                expected: self.currency,
                actual: other.currency,
            });
        }
        self.minor_units
            .checked_add(other.minor_units)
            .map(|units| Self::new(self.currency, units))
            .ok_or(KernelError::Overflow)
    }

    /// 同じ通貨同士を減算する。
    ///
    /// # Errors
    ///
    /// - 通貨が異なるとき [`KernelError::CurrencyMismatch`]
    /// - `i64` の範囲を超えたとき [`KernelError::Overflow`]
    pub fn checked_sub(self, other: Self) -> Result<Self, KernelError> {
        if self.currency != other.currency {
            return Err(KernelError::CurrencyMismatch {
                expected: self.currency,
                actual: other.currency,
            });
        }
        self.minor_units
            .checked_sub(other.minor_units)
            .map(|units| Self::new(self.currency, units))
            .ok_or(KernelError::Overflow)
    }

    /// 通貨が JPY のときだけ [`Yen`] にする。
    ///
    /// # Errors
    ///
    /// JPY 以外のとき [`KernelError::CurrencyMismatch`] を返す。
    pub fn as_yen(self) -> Result<Yen, KernelError> {
        match self.currency {
            Currency::Jpy => Ok(Yen::new(self.minor_units)),
            Currency::Usd => Err(KernelError::CurrencyMismatch {
                expected: Currency::Jpy,
                actual: Currency::Usd,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serde_serializes_currency_codes() {
        let json = serde_json::to_string(&Currency::Usd).unwrap();
        assert_eq!(json, "\"USD\"");
    }

    #[test]
    fn serde_deserializes_currency_codes() {
        let currency: Currency = serde_json::from_str("\"JPY\"").unwrap();
        assert_eq!(currency, Currency::Jpy);
    }

    #[test]
    fn minor_unit_digits_for_jpy_is_zero() {
        assert_eq!(Currency::Jpy.minor_unit_digits(), 0);
    }

    #[test]
    fn minor_unit_digits_for_usd_is_two() {
        assert_eq!(Currency::Usd.minor_unit_digits(), 2);
    }

    #[test]
    fn display_formats_currency_code() {
        assert_eq!(Currency::Usd.to_string(), "USD");
    }

    #[test]
    fn serde_roundtrips_fx_amount() {
        let amount = FxAmount::new(Currency::Usd, 10_000);
        let json = serde_json::to_string(&amount).unwrap();
        let back: FxAmount = serde_json::from_str(&json).unwrap();
        assert_eq!(back, amount);
    }

    #[test]
    fn checked_add_sums_same_currency() {
        let sum = FxAmount::new(Currency::Usd, 100)
            .checked_add(FxAmount::new(Currency::Usd, 25))
            .unwrap();
        assert_eq!(sum, FxAmount::new(Currency::Usd, 125));
    }

    #[test]
    fn checked_add_rejects_different_currencies() {
        let err = FxAmount::new(Currency::Usd, 100)
            .checked_add(FxAmount::new(Currency::Jpy, 100))
            .unwrap_err();
        assert_eq!(
            err,
            KernelError::CurrencyMismatch {
                expected: Currency::Usd,
                actual: Currency::Jpy,
            }
        );
    }

    #[test]
    fn checked_add_returns_overflow_at_i64_max() {
        let err = FxAmount::new(Currency::Usd, i64::MAX)
            .checked_add(FxAmount::new(Currency::Usd, 1))
            .unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn checked_sub_rejects_different_currencies() {
        let err = FxAmount::new(Currency::Jpy, 100)
            .checked_sub(FxAmount::new(Currency::Usd, 100))
            .unwrap_err();
        assert_eq!(
            err,
            KernelError::CurrencyMismatch {
                expected: Currency::Jpy,
                actual: Currency::Usd,
            }
        );
    }

    #[test]
    fn as_yen_converts_jpy_amount() {
        let yen = FxAmount::new(Currency::Jpy, 1_500).as_yen().unwrap();
        assert_eq!(yen, Yen::new(1_500));
    }

    #[test]
    fn as_yen_rejects_non_jpy_amount() {
        let err = FxAmount::new(Currency::Usd, 1_500).as_yen().unwrap_err();
        assert_eq!(
            err,
            KernelError::CurrencyMismatch {
                expected: Currency::Jpy,
                actual: Currency::Usd,
            }
        );
    }
}
