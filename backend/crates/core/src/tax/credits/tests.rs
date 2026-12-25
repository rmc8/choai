//! 住宅借入金等特別控除の単体テスト。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]
#![allow(
    clippy::unreadable_literal,
    reason = "金額のテスト値は桁数の把握を優先する"
)]

use super::*;

fn base_input(year: i32, category: HousingCategory) -> HousingLoanCreditInput {
    HousingLoanCreditInput {
        residence_year: TaxYear::new(year).unwrap(),
        total_income: Yen::new(6_000_000),
        year_end_loan_balance: Yen::new(40_000_000),
        category,
        child_rearing_or_young_couple: false,
        income_tax_before_credit: Yen::new(300_000),
        resident_taxable_income: Yen::new(4_000_000),
    }
}

#[test]
fn loan_limits_match_r7_and_r8_tables() {
    let cases = [
        (
            2025,
            HousingCategory::LongTermQualityOrLowCarbon,
            false,
            45_000_000,
        ),
        (
            2025,
            HousingCategory::LongTermQualityOrLowCarbon,
            true,
            50_000_000,
        ),
        (2025, HousingCategory::ZehLevel, false, 35_000_000),
        (2025, HousingCategory::ZehLevel, true, 45_000_000),
        (
            2025,
            HousingCategory::EnergySavingStandard,
            false,
            30_000_000,
        ),
        (
            2025,
            HousingCategory::EnergySavingStandard,
            true,
            40_000_000,
        ),
        (2025, HousingCategory::Other, true, 0),
        (
            2026,
            HousingCategory::EnergySavingStandard,
            false,
            20_000_000,
        ),
        (
            2026,
            HousingCategory::EnergySavingStandard,
            true,
            30_000_000,
        ),
    ];
    for (year, category, child, expected) in cases {
        let mut input = base_input(year, category);
        input.child_rearing_or_young_couple = child;
        let result = calculate_housing_loan_credit(&input).unwrap();
        assert_eq!(result.loan_limit, Yen::new(expected));
    }
}

#[test]
fn caps_and_resident_tax_estimate() {
    // 残高 4,000万, ZEH 一般(上限 3,500万) → 3,500万 × 0.7% = 245,000
    // 所得税上限 180,000 → 不足 65,000 → 住民税目安 min(65,000, 97,500) = 65,000
    let mut input = base_input(2025, HousingCategory::ZehLevel);
    input.income_tax_before_credit = Yen::new(180_000);
    let result = calculate_housing_loan_credit(&input).unwrap();
    assert!(result.eligible);
    assert_eq!(result.applicable_balance, Yen::new(35_000_000));
    assert_eq!(result.credit_before_tax_cap, Yen::new(245_000));
    assert_eq!(result.income_tax_credit, Yen::new(180_000));
    assert_eq!(result.unused_credit, Yen::new(65_000));
    assert_eq!(result.estimated_resident_tax_credit, Yen::new(65_000));
    assert_ne!(result.sources.len(), 0);
    assert_ne!(result.assumptions.len(), 0);
    assert_ne!(result.disclaimer, "");
}

#[test]
fn income_limit_and_errors() {
    let mut over = base_input(2025, HousingCategory::LongTermQualityOrLowCarbon);
    over.total_income = Yen::new(20_000_001);
    let result = calculate_housing_loan_credit(&over).unwrap();
    assert!(!result.eligible);
    assert_eq!(result.income_tax_credit, Yen::ZERO);

    assert!(matches!(
        calculate_housing_loan_credit(&base_input(2024, HousingCategory::ZehLevel)),
        Err(TaxError::UnsupportedTaxYear(2024))
    ));

    let mut neg = base_input(2025, HousingCategory::ZehLevel);
    neg.year_end_loan_balance = Yen::new(-1);
    assert!(matches!(
        calculate_housing_loan_credit(&neg),
        Err(TaxError::NegativeAmount {
            field: "year_end_loan_balance",
            ..
        })
    ));
}
