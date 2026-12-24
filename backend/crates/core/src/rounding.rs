use crate::{KernelError, Yen};

/// `amount` 以下で最大の `unit` の倍数（−∞ 方向へ切り捨て）を返す。
///
/// # Errors
///
/// - `unit <= 0` のとき [`KernelError::InvalidUnit`]
/// - 結果が `i64` の範囲を超えたとき [`KernelError::Overflow`]
pub fn floor_to(amount: Yen, unit: i64) -> Result<Yen, KernelError> {
    if unit <= 0 {
        return Err(KernelError::InvalidUnit(unit));
    }
    let unit = i128::from(unit);
    let amount = i128::from(amount.as_i64());
    let floored = amount - amount.rem_euclid(unit);
    to_yen(floored)
}

/// `amount` 以上で最小の `unit` の倍数（+∞ 方向へ切り上げ）を返す。
///
/// # Errors
///
/// - `unit <= 0` のとき [`KernelError::InvalidUnit`]
/// - 結果が `i64` の範囲を超えたとき [`KernelError::Overflow`]
pub fn ceil_to(amount: Yen, unit: i64) -> Result<Yen, KernelError> {
    if unit <= 0 {
        return Err(KernelError::InvalidUnit(unit));
    }
    let unit = i128::from(unit);
    let amount = i128::from(amount.as_i64());
    let remainder = amount.rem_euclid(unit);
    let ceiled = if remainder == 0 {
        amount
    } else {
        amount + (unit - remainder)
    };
    to_yen(ceiled)
}

/// `amount * numerator / denominator` を計算し、小数部を −∞ 方向へ切り捨てる。
///
/// 中間計算は `i128` で行い、`i64` へ入らない結果はエラーにする。
///
/// # Errors
///
/// - `denominator <= 0` のとき [`KernelError::InvalidDenominator`]
/// - 結果が `i64` の範囲を超えたとき [`KernelError::Overflow`]
pub fn mul_div_floor(amount: Yen, numerator: i64, denominator: i64) -> Result<Yen, KernelError> {
    let product = checked_product(amount, numerator, denominator)?;
    to_yen(product.div_euclid(i128::from(denominator)))
}

/// `amount * numerator / denominator` を計算し、小数部を +∞ 方向へ切り上げる。
///
/// 中間計算は `i128` で行い、`i64` へ入らない結果はエラーにする。
///
/// # Errors
///
/// - `denominator <= 0` のとき [`KernelError::InvalidDenominator`]
/// - 結果が `i64` の範囲を超えたとき [`KernelError::Overflow`]
pub fn mul_div_ceil(amount: Yen, numerator: i64, denominator: i64) -> Result<Yen, KernelError> {
    let product = checked_product(amount, numerator, denominator)?;
    let denominator = i128::from(denominator);
    let quotient = product.div_euclid(denominator);
    let rounded = if product.rem_euclid(denominator) == 0 {
        quotient
    } else {
        quotient.checked_add(1).ok_or(KernelError::Overflow)?
    };
    to_yen(rounded)
}

fn checked_product(amount: Yen, numerator: i64, denominator: i64) -> Result<i128, KernelError> {
    if denominator <= 0 {
        return Err(KernelError::InvalidDenominator(denominator));
    }
    i128::from(amount.as_i64())
        .checked_mul(i128::from(numerator))
        .ok_or(KernelError::Overflow)
}

fn to_yen(value: i128) -> Result<Yen, KernelError> {
    i64::try_from(value)
        .map(Yen::new)
        .map_err(|_| KernelError::Overflow)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_to_rounds_down_to_multiple_of_unit() {
        let result = floor_to(Yen::new(1_500), 1_000).unwrap();
        assert_eq!(result, Yen::new(1_000));
    }

    #[test]
    fn floor_to_returns_amount_when_already_multiple() {
        let result = floor_to(Yen::new(2_000), 1_000).unwrap();
        assert_eq!(result, Yen::new(2_000));
    }

    #[test]
    fn floor_to_rounds_toward_negative_infinity() {
        let result = floor_to(Yen::new(-1), 1_000).unwrap();
        assert_eq!(result, Yen::new(-1_000));
    }

    #[test]
    fn floor_to_returns_zero_for_values_below_unit() {
        let result = floor_to(Yen::new(999), 1_000).unwrap();
        assert_eq!(result, Yen::ZERO);
    }

    #[test]
    fn floor_to_handles_each_unit() {
        let units = [1_i64, 10, 100, 1_000];
        for unit in units {
            let result = floor_to(Yen::new(1_999), unit).unwrap();
            assert_eq!(result, Yen::new(1_999 - (1_999 % unit)));
        }
    }

    #[test]
    fn floor_to_rejects_non_positive_unit() {
        let err = floor_to(Yen::new(1_000), 0).unwrap_err();
        assert_eq!(err, KernelError::InvalidUnit(0));
    }

    #[test]
    fn floor_to_returns_overflow_when_result_is_below_i64_min() {
        let err = floor_to(Yen::new(i64::MIN), 1_000).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn ceil_to_rounds_up_to_multiple_of_unit() {
        let result = ceil_to(Yen::new(1_001), 1_000).unwrap();
        assert_eq!(result, Yen::new(2_000));
    }

    #[test]
    fn ceil_to_returns_amount_when_already_multiple() {
        let result = ceil_to(Yen::new(2_000), 1_000).unwrap();
        assert_eq!(result, Yen::new(2_000));
    }

    #[test]
    fn ceil_to_rounds_toward_positive_infinity() {
        let result = ceil_to(Yen::new(-1), 1_000).unwrap();
        assert_eq!(result, Yen::ZERO);
    }

    #[test]
    fn ceil_to_handles_each_unit() {
        let units = [1_i64, 10, 100, 1_000];
        for unit in units {
            let remainder = 1_999 % unit;
            let expected = if remainder == 0 {
                1_999
            } else {
                1_999 + (unit - remainder)
            };
            let result = ceil_to(Yen::new(1_999), unit).unwrap();
            assert_eq!(result, Yen::new(expected));
        }
    }

    #[test]
    fn ceil_to_rejects_non_positive_unit() {
        let err = ceil_to(Yen::new(1_000), -10).unwrap_err();
        assert_eq!(err, KernelError::InvalidUnit(-10));
    }

    #[test]
    fn ceil_to_returns_overflow_when_result_is_above_i64_max() {
        let err = ceil_to(Yen::new(i64::MAX), 1_000).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn mul_div_floor_calculates_tax_rate_product() {
        let result = mul_div_floor(Yen::new(100_000), 78, 1_000).unwrap();
        assert_eq!(result, Yen::new(7_800));
    }

    #[test]
    fn mul_div_floor_rounds_positive_fraction_down() {
        let result = mul_div_floor(Yen::new(1), 78, 1_000).unwrap();
        assert_eq!(result, Yen::ZERO);
    }

    #[test]
    fn mul_div_floor_rounds_negative_fraction_down() {
        let result = mul_div_floor(Yen::new(-1), 78, 1_000).unwrap();
        assert_eq!(result, Yen::new(-1));
    }

    #[test]
    fn mul_div_ceil_rounds_positive_fraction_up() {
        let result = mul_div_ceil(Yen::new(1), 78, 1_000).unwrap();
        assert_eq!(result, Yen::new(1));
    }

    #[test]
    fn mul_div_ceil_rounds_negative_fraction_up() {
        let result = mul_div_ceil(Yen::new(-1), 78, 1_000).unwrap();
        assert_eq!(result, Yen::ZERO);
    }

    #[test]
    fn mul_div_ceil_returns_exact_value_when_divisible() {
        let result = mul_div_ceil(Yen::new(1_000), 21, 1_000).unwrap();
        assert_eq!(result, Yen::new(21));
    }

    #[test]
    fn mul_div_floor_rejects_zero_denominator() {
        let err = mul_div_floor(Yen::new(100), 1, 0).unwrap_err();
        assert_eq!(err, KernelError::InvalidDenominator(0));
    }

    #[test]
    fn mul_div_ceil_rejects_negative_denominator() {
        let err = mul_div_ceil(Yen::new(100), 1, -1).unwrap_err();
        assert_eq!(err, KernelError::InvalidDenominator(-1));
    }

    #[test]
    fn mul_div_floor_returns_overflow_when_result_exceeds_i64() {
        let err = mul_div_floor(Yen::new(i64::MAX), i64::MAX, 1).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }

    #[test]
    fn mul_div_ceil_returns_overflow_when_result_exceeds_i64() {
        let err = mul_div_ceil(Yen::new(i64::MAX), i64::MAX, 1).unwrap_err();
        assert_eq!(err, KernelError::Overflow);
    }
}
