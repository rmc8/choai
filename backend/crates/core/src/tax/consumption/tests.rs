//! 消費税・地方消費税計算の単体テスト。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]
#![allow(
    clippy::unreadable_literal,
    reason = "金額のテスト値は桁数の把握を優先する"
)]

use super::*;

fn base_input(year: i32, method: ConsumptionMethod) -> ConsumptionTaxInput {
    ConsumptionTaxInput {
        tax_year: TaxYear::new(year).unwrap(),
        method,
        standard_sales_tax_included: Yen::ZERO,
        reduced_sales_tax_included: Yen::ZERO,
        standard_purchases_tax_included: Yen::ZERO,
        reduced_purchases_tax_included: Yen::ZERO,
        simplified_sales: Vec::new(),
        interim_national_tax: Yen::ZERO,
        interim_local_tax: Yen::ZERO,
    }
}

#[test]
fn two_wari_standard_only() {
    let mut input = base_input(2025, ConsumptionMethod::TwoWariSpecial);
    // 税込 5,500,000 → 課税標準 5,000,000 → 国税売上税額 390,000
    // 2割特例 控除 312,000 → 国税納付 78,000 → 地方税 22,000 → 合計 100,000
    input.standard_sales_tax_included = Yen::new(5_500_000);
    let result = calculate_consumption_tax(&input).unwrap();
    assert_eq!(result.standard_taxable_base, Yen::new(5_000_000));
    assert_eq!(result.reduced_taxable_base, Yen::ZERO);
    assert_eq!(result.output_national_tax, Yen::new(390_000));
    assert_eq!(result.input_credit_national_tax, Yen::new(312_000));
    assert_eq!(result.national_tax_due, Yen::new(78_000));
    assert_eq!(result.local_tax_due, Yen::new(22_000));
    assert_eq!(result.total_filing_tax, Yen::new(100_000));
    assert_ne!(result.sources.len(), 0);
    assert_ne!(result.assumptions.len(), 0);
    assert_ne!(result.disclaimer, "");
}

#[test]
fn two_wari_mixed_rates_and_interim() {
    let mut input = base_input(2026, ConsumptionMethod::TwoWariSpecial);
    // 標準 1,100,000 → base 1,000,000 → 78,000
    // 軽減 1,080,000 → base 1,000,000 → 62,400
    // output = 140,400, credit(80%) = 112,320, raw = 28,080 → due = 28,000
    // local = floor(28,000 * 22 / 78) = 7,897 → due = 7,800
    input.standard_sales_tax_included = Yen::new(1_100_000);
    input.reduced_sales_tax_included = Yen::new(1_080_000);
    input.interim_national_tax = Yen::new(10_000);
    input.interim_local_tax = Yen::new(2_000);
    let result = calculate_consumption_tax(&input).unwrap();
    assert_eq!(result.output_national_tax, Yen::new(140_400));
    assert_eq!(result.input_credit_national_tax, Yen::new(112_320));
    assert_eq!(result.national_tax_due, Yen::new(28_000));
    assert_eq!(result.local_tax_due, Yen::new(7_800));
    assert_eq!(result.filing_national_tax, Yen::new(18_000));
    assert_eq!(result.filing_local_tax, Yen::new(5_800));
    assert_eq!(result.total_filing_tax, Yen::new(23_800));
}

#[test]
fn simplified_all_business_classes() {
    for (class, expected_credit) in [
        (SimplifiedBusinessClass::Class1, 70_200), // 90%
        (SimplifiedBusinessClass::Class2, 62_400), // 80%
        (SimplifiedBusinessClass::Class3, 54_600), // 70%
        (SimplifiedBusinessClass::Class4, 46_800), // 60%
        (SimplifiedBusinessClass::Class5, 39_000), // 50%
        (SimplifiedBusinessClass::Class6, 31_200), // 40%
    ] {
        let mut input = base_input(2025, ConsumptionMethod::Simplified);
        input.simplified_sales.push(SimplifiedSaleInput {
            class,
            standard_sales_tax_included: Yen::new(1_100_000), // output 78,000
            reduced_sales_tax_included: Yen::ZERO,
        });
        let result = calculate_consumption_tax(&input).unwrap();
        assert_eq!(
            result.input_credit_national_tax,
            Yen::new(expected_credit),
            "{class:?}"
        );
    }
}

#[test]
fn simplified_multiple_classes() {
    let mut input = base_input(2025, ConsumptionMethod::Simplified);
    input.simplified_sales = vec![
        SimplifiedSaleInput {
            class: SimplifiedBusinessClass::Class5,
            standard_sales_tax_included: Yen::new(2_200_000), // base 2M, output 156,000, credit 78,000
            reduced_sales_tax_included: Yen::ZERO,
        },
        SimplifiedSaleInput {
            class: SimplifiedBusinessClass::Class2,
            standard_sales_tax_included: Yen::ZERO,
            reduced_sales_tax_included: Yen::new(1_080_000), // base 1M, output 62,400, credit 49,920
        },
    ];
    let result = calculate_consumption_tax(&input).unwrap();
    assert_eq!(result.output_national_tax, Yen::new(218_400));
    assert_eq!(result.input_credit_national_tax, Yen::new(127_920));
    assert_eq!(result.national_tax_due, Yen::new(90_400)); // 90,480 → 90,400
}

#[test]
fn standard_payment_and_refund() {
    // 納付ケース
    let mut pay = base_input(2025, ConsumptionMethod::Standard);
    pay.standard_sales_tax_included = Yen::new(11_000_000); // base 10M, output 780,000
    pay.standard_purchases_tax_included = Yen::new(5_500_000); // credit 390,000
    let paid = calculate_consumption_tax(&pay).unwrap();
    assert_eq!(paid.national_tax_due, Yen::new(390_000));
    assert_eq!(paid.local_tax_due, Yen::new(110_000));
    assert_eq!(paid.total_filing_tax, Yen::new(500_000));

    // 還付ケース（負値のまま保持、100 円未満切捨てしない）
    let mut refund = base_input(2025, ConsumptionMethod::Standard);
    refund.standard_sales_tax_included = Yen::new(1_100_000); // output 78,000
    refund.standard_purchases_tax_included = Yen::new(2_200_000); // credit 156,000
    let refunded = calculate_consumption_tax(&refund).unwrap();
    assert_eq!(refunded.national_tax_due, Yen::new(-78_000));
    assert_eq!(refunded.local_tax_due, Yen::new(-22_000));
    assert_eq!(refunded.total_filing_tax, Yen::new(-100_000));
}

#[test]
fn rounding_and_validation_errors() {
    // 課税標準額 1,000 円未満切捨て
    let mut round = base_input(2025, ConsumptionMethod::TwoWariSpecial);
    round.standard_sales_tax_included = Yen::new(1_101_099); // /110*100 = 1,000,999 → 1,000,000
    let result = calculate_consumption_tax(&round).unwrap();
    assert_eq!(result.standard_taxable_base, Yen::new(1_000_000));

    // 未対応年分
    assert!(matches!(
        calculate_consumption_tax(&base_input(2024, ConsumptionMethod::Standard)),
        Err(TaxError::UnsupportedTaxYear(2024))
    ));
    assert!(matches!(
        calculate_consumption_tax(&base_input(2027, ConsumptionMethod::Standard)),
        Err(TaxError::UnsupportedTaxYear(2027))
    ));

    // 負の入力
    let mut negative = base_input(2025, ConsumptionMethod::Standard);
    negative.standard_sales_tax_included = Yen::new(-1);
    assert!(matches!(
        calculate_consumption_tax(&negative),
        Err(TaxError::NegativeAmount {
            field: "standard_sales_tax_included",
            ..
        })
    ));
}
