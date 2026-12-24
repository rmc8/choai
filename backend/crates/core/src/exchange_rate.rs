use serde::{Deserialize, Serialize};

use crate::{Currency, FxAmount, KernelError};

/// 為替レート。1 base 通貨単位あたりの quote 通貨単位を有理数で表す。
///
/// 例: 1 USD = 150.25 JPY は `base = Usd`, `quote = Jpy`,
/// `numerator = 15_025`, `denominator = 100`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeRate {
    base: Currency,
    quote: Currency,
    numerator: i64,
    denominator: i64,
}

impl ExchangeRate {
    /// レートを作る。
    ///
    /// # Errors
    ///
    /// `base == quote`、`numerator <= 0`、`denominator <= 0` のとき
    /// [`KernelError::InvalidRate`] を返す。
    pub fn new(
        base: Currency,
        quote: Currency,
        numerator: i64,
        denominator: i64,
    ) -> Result<Self, KernelError> {
        if base == quote {
            return Err(KernelError::InvalidRate {
                reason: "base と quote が同じです",
                base,
                quote,
                numerator,
                denominator,
            });
        }
        if numerator <= 0 {
            return Err(KernelError::InvalidRate {
                reason: "分子は正の整数でなければなりません",
                base,
                quote,
                numerator,
                denominator,
            });
        }
        if denominator <= 0 {
            return Err(KernelError::InvalidRate {
                reason: "分母は正の整数でなければなりません",
                base,
                quote,
                numerator,
                denominator,
            });
        }
        Ok(Self {
            base,
            quote,
            numerator,
            denominator,
        })
    }

    /// `amount` を quote 通貨の最小通貨単位へ換算し、端数を切り捨てる。
    ///
    /// 換算式は
    /// `quote_minor = base_minor * numerator * 10^quote_digits / (denominator * 10^base_digits)`
    /// （小数部は −∞ 方向へ切り捨て）。中間計算は `i128` で行う。
    ///
    /// # Errors
    ///
    /// - `amount.currency != base` のとき [`KernelError::CurrencyMismatch`]
    /// - 結果が `i64` の範囲を超えたとき [`KernelError::Overflow`]
    pub fn convert_floor(self, amount: FxAmount) -> Result<FxAmount, KernelError> {
        self.convert(amount, Rounding::Floor)
    }

    /// `amount` を quote 通貨の最小通貨単位へ換算し、端数を切り上げる。
    ///
    /// 換算式は [`ExchangeRate::convert_floor`] と同じで、小数部は +∞ 方向へ切り上げ。
    ///
    /// # Errors
    ///
    /// - `amount.currency != base` のとき [`KernelError::CurrencyMismatch`]
    /// - 結果が `i64` の範囲を超えたとき [`KernelError::Overflow`]
    pub fn convert_ceil(self, amount: FxAmount) -> Result<FxAmount, KernelError> {
        self.convert(amount, Rounding::Ceil)
    }

    fn convert(self, amount: FxAmount, rounding: Rounding) -> Result<FxAmount, KernelError> {
        if amount.currency() != self.base {
            return Err(KernelError::CurrencyMismatch {
                expected: self.base,
                actual: amount.currency(),
            });
        }

        let numerator = i128::from(amount.minor_units())
            .checked_mul(i128::from(self.numerator))
            .ok_or(KernelError::Overflow)?
            .checked_mul(pow10(self.quote.minor_unit_digits()))
            .ok_or(KernelError::Overflow)?;
        let denominator = i128::from(self.denominator)
            .checked_mul(pow10(self.base.minor_unit_digits()))
            .ok_or(KernelError::Overflow)?;

        let converted = match rounding {
            Rounding::Floor => numerator.div_euclid(denominator),
            Rounding::Ceil => div_ceil_euclid(numerator, denominator),
        };
        let minor_units = i64::try_from(converted).map_err(|_| KernelError::Overflow)?;
        Ok(FxAmount::new(self.quote, minor_units))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rounding {
    Floor,
    Ceil,
}

fn pow10(digits: u32) -> i128 {
    10_i128.pow(digits)
}

/// 正の分母で割った商を +∞ 方向へ切り上げる。
fn div_ceil_euclid(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator.div_euclid(denominator);
    if numerator.rem_euclid(denominator) == 0 {
        quotient
    } else {
        quotient + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Yen;

    #[test]
    fn exchange_rate_rejects_same_base_and_quote() {
        let err = ExchangeRate::new(Currency::Usd, Currency::Usd, 1, 1).unwrap_err();
        assert!(matches!(err, KernelError::InvalidRate { .. }));
    }

    #[test]
    fn exchange_rate_rejects_non_positive_numerator() {
        let err = ExchangeRate::new(Currency::Usd, Currency::Jpy, 0, 1).unwrap_err();
        assert!(matches!(err, KernelError::InvalidRate { .. }));
    }

    #[test]
    fn exchange_rate_rejects_non_positive_denominator() {
        let err = ExchangeRate::new(Currency::Usd, Currency::Jpy, 1, 0).unwrap_err();
        assert!(matches!(err, KernelError::InvalidRate { .. }));
    }

    #[test]
    fn exchange_rate_error_includes_offending_values() {
        let err = ExchangeRate::new(Currency::Usd, Currency::Jpy, 0, 100).unwrap_err();
        assert_eq!(
            err.to_string(),
            "為替レートが不正です（分子は正の整数でなければなりません）: base=USD, quote=JPY, numerator=0, denominator=100"
        );
    }

    #[test]
    fn convert_floor_matches_usd_to_jpy_example() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate
            .convert_floor(FxAmount::new(Currency::Usd, 10_000))
            .unwrap();
        assert_eq!(yen, FxAmount::new(Currency::Jpy, 15_025));
    }

    #[test]
    fn convert_floor_rounds_down() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate
            .convert_floor(FxAmount::new(Currency::Usd, 123))
            .unwrap();
        assert_eq!(yen, FxAmount::new(Currency::Jpy, 184));
    }

    #[test]
    fn convert_ceil_rounds_up() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate
            .convert_ceil(FxAmount::new(Currency::Usd, 123))
            .unwrap();
        assert_eq!(yen, FxAmount::new(Currency::Jpy, 185));
    }

    #[test]
    fn convert_floor_rounds_negative_amount_down() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate
            .convert_floor(FxAmount::new(Currency::Usd, -123))
            .unwrap();
        assert_eq!(yen, FxAmount::new(Currency::Jpy, -185));
    }

    #[test]
    fn convert_ceil_rounds_negative_amount_up() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate
            .convert_ceil(FxAmount::new(Currency::Usd, -123))
            .unwrap();
        assert_eq!(yen, FxAmount::new(Currency::Jpy, -184));
    }

    #[test]
    fn convert_floor_handles_jpy_to_usd() {
        // 1 JPY = 0.01 USD
        let rate = ExchangeRate::new(Currency::Jpy, Currency::Usd, 1, 100).unwrap();
        let usd = rate
            .convert_floor(FxAmount::new(Currency::Jpy, 15_025))
            .unwrap();
        assert_eq!(usd, FxAmount::new(Currency::Usd, 15_025));
    }

    #[test]
    fn convert_returns_zero_for_zero_amount() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate.convert_floor(FxAmount::new(Currency::Usd, 0)).unwrap();
        assert_eq!(yen, FxAmount::new(Currency::Jpy, 0));
    }

    #[test]
    fn convert_floor_rejects_currency_mismatch() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let err = rate
            .convert_floor(FxAmount::new(Currency::Jpy, 100))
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
    fn convert_ceil_returns_overflow_when_result_exceeds_i64() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, i64::MAX, 1).unwrap();
        let err = rate
            .convert_ceil(FxAmount::new(Currency::Usd, i64::MAX))
            .unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn convert_floor_can_be_followed_by_as_yen() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let yen = rate
            .convert_floor(FxAmount::new(Currency::Usd, 10_000))
            .unwrap()
            .as_yen()
            .unwrap();
        assert_eq!(yen, Yen::new(15_025));
    }

    #[test]
    fn serde_roundtrips_exchange_rate() {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let json = serde_json::to_string(&rate).unwrap();
        let back: ExchangeRate = serde_json::from_str(&json).unwrap();
        assert_eq!(back, rate);
    }
}
