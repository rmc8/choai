//! 個人住民税・ふるさと納税計算の単体テスト。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]
#![allow(
    clippy::unreadable_literal,
    reason = "金額のテスト値は桁数の把握を優先する"
)]

use super::*;

fn base_input(year: i32) -> ResidentTaxInput {
    ResidentTaxInput {
        tax_year: TaxYear::new(year).unwrap(),
        total_income: Yen::new(4_000_000),
        deductions_excluding_basic: Yen::new(600_000),
        human_deduction_diff: Yen::new(50_000),
        income_tax_marginal_rate_percent: 10,
        furusato_donation: Yen::ZERO,
        include_per_capita_tax: true,
    }
}

#[test]
fn basic_deduction_boundaries() {
    for (income, expected) in [
        (24_000_000, 430_000),
        (24_000_001, 290_000),
        (24_500_000, 290_000),
        (24_500_001, 150_000),
        (25_000_000, 150_000),
        (25_000_001, 0),
    ] {
        let mut input = base_input(2025);
        input.total_income = Yen::new(income);
        let result = calculate_resident_tax(&input).unwrap();
        assert_eq!(
            result.basic_deduction,
            Yen::new(expected),
            "income={income}"
        );
    }
}

#[test]
fn adjustment_credit_branches() {
    // 課税所得 2,000,000 以下
    let mut low = base_input(2025);
    low.total_income = Yen::new(2_000_000);
    low.deductions_excluding_basic = Yen::ZERO;
    // taxable = 1,570,000, min(50,000, 1,570,000) * 5% = 2,500
    assert_eq!(
        calculate_resident_tax(&low).unwrap().adjustment_credit,
        Yen::new(2_500)
    );

    // 課税所得 2,000,000 超 → 下限 2,500
    let high = base_input(2025);
    assert_eq!(
        calculate_resident_tax(&high).unwrap().adjustment_credit,
        Yen::new(2_500)
    );

    // 合計所得 25,000,000 超 → 0
    let mut over = base_input(2025);
    over.total_income = Yen::new(26_000_000);
    assert_eq!(
        calculate_resident_tax(&over).unwrap().adjustment_credit,
        Yen::ZERO
    );
}

#[test]
fn resident_tax_and_per_capita() {
    let input = base_input(2025);
    // taxable = 4,000,000 - 430,000 - 600,000 = 2,970,000
    // before_credits = 297,000, adj = 2,500, before_furusato = 294,500
    // per_capita = 4,000, forest = 1,000 → total = 299,500
    let result = calculate_resident_tax(&input).unwrap();
    assert_eq!(result.taxable_income, Yen::new(2_970_000));
    assert_eq!(result.income_levy_before_credits, Yen::new(297_000));
    assert_eq!(result.income_levy_before_furusato, Yen::new(294_500));
    assert_eq!(result.per_capita_tax, Yen::new(4_000));
    assert_eq!(result.forest_environment_tax, Yen::new(1_000));
    assert_eq!(result.total_tax, Yen::new(299_500));
    assert_ne!(result.sources.len(), 0);
    assert_ne!(result.assumptions.len(), 0);
    assert_ne!(result.disclaimer, "");

    let mut without = input;
    without.include_per_capita_tax = false;
    let res_without = calculate_resident_tax(&without).unwrap();
    assert_eq!(res_without.per_capita_tax, Yen::ZERO);
    assert_eq!(res_without.forest_environment_tax, Yen::ZERO);
    assert_eq!(res_without.total_tax, Yen::new(294_500));
}

#[test]
fn furusato_limit_and_cap_behavior() {
    let base = base_input(2025);
    let limit = estimate_furusato_limit(&base).unwrap();
    assert_eq!(limit.income_levy_before_furusato, Yen::new(294_500));
    assert_eq!(limit.resident_special_credit_limit, Yen::new(58_900));
    assert!(limit.estimated_limit > Yen::new(70_000));
    assert_eq!(limit.estimated_limit.as_i64() % 1_000, 0);

    // 推定上限で寄附した場合、自己負担は約 2,000 円
    let mut at_limit = base.clone();
    at_limit.furusato_donation = limit.estimated_limit;
    let at_res = calculate_resident_tax(&at_limit).unwrap();
    assert!(at_res.furusato.net_self_burden <= Yen::new(2_010));
    assert!(at_res.furusato.net_self_burden >= Yen::new(2_000));

    // 上限を大きく超えると特例分が頭打ちになり自己負担が増える
    let mut over = base;
    over.furusato_donation = limit.estimated_limit.checked_add(Yen::new(50_000)).unwrap();
    let over_res = calculate_resident_tax(&over).unwrap();
    assert_eq!(
        over_res.furusato.resident_special_credit,
        over_res.furusato.resident_special_credit_limit
    );
    assert!(over_res.furusato.net_self_burden > Yen::new(30_000));
}

#[test]
fn furusato_under_2000_and_errors() {
    let mut small = base_input(2026);
    small.furusato_donation = Yen::new(2_000);
    let res = calculate_resident_tax(&small).unwrap();
    assert_eq!(res.furusato.total_credit, Yen::ZERO);
    assert_eq!(res.furusato.net_self_burden, Yen::new(2_000));

    assert!(matches!(
        calculate_resident_tax(&base_input(2024)),
        Err(TaxError::UnsupportedTaxYear(2024))
    ));
    assert!(matches!(
        estimate_furusato_limit(&base_input(2027)),
        Err(TaxError::UnsupportedTaxYear(2027))
    ));

    let mut neg = base_input(2025);
    neg.furusato_donation = Yen::new(-1);
    assert!(matches!(
        calculate_resident_tax(&neg),
        Err(TaxError::NegativeAmount {
            field: "furusato_donation",
            ..
        })
    ));

    let mut bad_rate = base_input(2025);
    bad_rate.income_tax_marginal_rate_percent = 12;
    assert!(matches!(
        calculate_resident_tax(&bad_rate),
        Err(TaxError::InvalidMarginalRate(12))
    ));
    assert!(matches!(
        estimate_furusato_limit(&bad_rate),
        Err(TaxError::InvalidMarginalRate(12))
    ));
}
