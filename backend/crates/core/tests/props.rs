//! Property tests for `choai-core`.

use choai_core::{
    Currency, ExchangeRate, FxAmount, KernelError, TaxYear, Yen, ceil_to, floor_to, mul_div_ceil,
    mul_div_floor,
};
use proptest::prelude::*;

fn units() -> impl Strategy<Value = i64> {
    prop::sample::select(vec![1_i64, 10, 100, 1_000])
}

fn currencies() -> impl Strategy<Value = Currency> {
    prop::sample::select(vec![Currency::Jpy, Currency::Usd])
}

proptest! {
    #[test]
    fn floor_to_returns_greatest_multiple_not_above(amount in any::<i64>(), unit in units()) {
        let unit_i128 = i128::from(unit);
        let expected = i128::from(amount) - i128::from(amount).rem_euclid(unit_i128);
        match floor_to(Yen::new(amount), unit) {
            Ok(floored) => {
                prop_assert_eq!(i128::from(floored.as_i64()), expected);
                prop_assert!(i128::from(floored.as_i64()) <= i128::from(amount));
                prop_assert!(i128::from(amount) < i128::from(floored.as_i64()) + unit_i128);
            }
            Err(KernelError::Overflow) => {
                prop_assert!(expected < i128::from(i64::MIN));
            }
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn ceil_to_returns_least_multiple_not_below(amount in any::<i64>(), unit in units()) {
        let unit_i128 = i128::from(unit);
        let a = i128::from(amount);
        let remainder = a.rem_euclid(unit_i128);
        let expected = if remainder == 0 { a } else { a + (unit_i128 - remainder) };
        match ceil_to(Yen::new(amount), unit) {
            Ok(ceiled) => {
                prop_assert_eq!(i128::from(ceiled.as_i64()), expected);
                prop_assert!(i128::from(ceiled.as_i64()) >= a);
                prop_assert!(a > i128::from(ceiled.as_i64()) - unit_i128);
            }
            Err(KernelError::Overflow) => {
                prop_assert!(expected > i128::from(i64::MAX));
            }
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn mul_div_floor_matches_exact_integer_division(
        amount in any::<i64>(),
        numerator in any::<i64>(),
        denominator in 1_i64..=i64::MAX,
    ) {
        let product = i128::from(amount) * i128::from(numerator);
        let expected = product.div_euclid(i128::from(denominator));
        match mul_div_floor(Yen::new(amount), numerator, denominator) {
            Ok(result) => prop_assert_eq!(i128::from(result.as_i64()), expected),
            Err(KernelError::Overflow) => prop_assert!(
                expected < i128::from(i64::MIN) || expected > i128::from(i64::MAX)
            ),
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn mul_div_ceil_matches_exact_integer_division(
        amount in any::<i64>(),
        numerator in any::<i64>(),
        denominator in 1_i64..=i64::MAX,
    ) {
        let product = i128::from(amount) * i128::from(numerator);
        let denominator_i128 = i128::from(denominator);
        let quotient = product.div_euclid(denominator_i128);
        let expected = if product.rem_euclid(denominator_i128) == 0 {
            quotient
        } else {
            quotient + 1
        };
        match mul_div_ceil(Yen::new(amount), numerator, denominator) {
            Ok(result) => prop_assert_eq!(i128::from(result.as_i64()), expected),
            Err(KernelError::Overflow) => prop_assert!(
                expected < i128::from(i64::MIN) || expected > i128::from(i64::MAX)
            ),
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn yen_serde_roundtrips_as_integer(amount in any::<i64>()) {
        let yen = Yen::new(amount);
        let json = serde_json::to_string(&yen).unwrap();
        let back: Yen = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(back, yen);
        prop_assert_eq!(json, amount.to_string());
    }

    #[test]
    fn fx_amount_serde_roundtrips(currency in currencies(), minor_units in any::<i64>()) {
        let amount = FxAmount::new(currency, minor_units);
        let json = serde_json::to_string(&amount).unwrap();
        let back: FxAmount = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(back, amount);
    }

    #[test]
    fn tax_year_serde_roundtrips(year in 1_i32..=9_999) {
        let tax_year = TaxYear::new(year).unwrap();
        let json = serde_json::to_string(&tax_year).unwrap();
        let back: TaxYear = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(back, tax_year);
    }

    #[test]
    fn exchange_rate_floor_and_ceil_differ_by_at_most_one(
        minor_units in -1_000_000_000_i64..=1_000_000_000_i64,
    ) {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let amount = FxAmount::new(Currency::Usd, minor_units);
        let floor = rate.convert_floor(amount).unwrap();
        let ceil = rate.convert_ceil(amount).unwrap();
        prop_assert!(floor.minor_units() <= ceil.minor_units());
        prop_assert!(ceil.minor_units() - floor.minor_units() <= 1);
    }
}
