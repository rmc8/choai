use super::*;

use crate::TaxYear;
use crate::tax::types::LocalTaxResidence;

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
}

fn input(
    income_tax: i64,
    reconstruction_tax: i64,
    total_income: i64,
    foreign_income: i64,
    foreign_tax: i64,
    residence: LocalTaxResidence,
    carryovers: &[ForeignTaxCarryover],
) -> ForeignTaxCreditInput<'_> {
    ForeignTaxCreditInput {
        tax_year: year(2026),
        income_tax_before_credit: Yen::new(income_tax),
        reconstruction_tax_before_credit: Yen::new(reconstruction_tax),
        total_income_amount: Yen::new(total_income),
        foreign_income: Yen::new(foreign_income),
        foreign_tax_paid: Yen::new(foreign_tax),
        local_tax_residence: residence,
        carryovers,
    }
}

fn base(foreign_tax: i64) -> ForeignTaxCreditResult {
    calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        foreign_tax,
        LocalTaxResidence::NonDesignatedCity,
        &[],
    ))
    .unwrap()
}

fn carryover(
    year_value: i32,
    excess: i64,
    income_margin: i64,
    prefectural_margin: i64,
    municipal_margin: i64,
) -> ForeignTaxCarryover {
    ForeignTaxCarryover {
        year: year(year_value),
        excess: Yen::new(excess),
        income_margin: Yen::new(income_margin),
        prefectural_margin: Yen::new(prefectural_margin),
        municipal_margin: Yen::new(municipal_margin),
    }
}

#[test]
fn limits_and_order_non_designated_city() {
    let result = base(50_000);
    assert_eq!(result.adjusted_foreign_income, Yen::new(3_000_000));
    assert_eq!(result.income_tax_limit, Yen::new(100_000));
    assert_eq!(result.reconstruction_tax_limit, Yen::new(2_100));
    assert_eq!(result.prefectural_tax_limit, Yen::new(12_000));
    assert_eq!(result.municipal_tax_limit, Yen::new(18_000));
    assert_eq!(result.local_tax_limit, Yen::new(30_000));
    assert_eq!(result.income_tax_credit, Yen::new(50_000));
    assert_eq!(result.reconstruction_tax_credit, Yen::ZERO);
    assert_eq!(result.prefectural_tax_credit, Yen::ZERO);
    assert_eq!(result.municipal_tax_credit, Yen::ZERO);
    assert_eq!(result.income_margin_current_year, Yen::new(50_000));
    assert_eq!(result.prefectural_margin_current_year, Yen::new(12_000));
    assert_eq!(result.municipal_margin_current_year, Yen::new(18_000));
    assert_eq!(result.excess_current_year, Yen::ZERO);
    assert!(result.carryover_out.iter().any(|row| {
        row.year == year(2026)
            && row.excess == Yen::ZERO
            && row.income_margin == Yen::new(50_000)
            && row.prefectural_margin == Yen::new(12_000)
            && row.municipal_margin == Yen::new(18_000)
    }));
}

#[test]
fn foreign_tax_exceeding_income_limit_flows_to_reconstruction_then_local() {
    // 105,000: 所得税 100,000 → 復興 2,100 → 道府県 2,900 → 市町村 0。
    let result = base(105_000);
    assert_eq!(result.income_tax_credit, Yen::new(100_000));
    assert_eq!(result.reconstruction_tax_credit, Yen::new(2_100));
    assert_eq!(result.prefectural_tax_credit, Yen::new(2_900));
    assert_eq!(result.municipal_tax_credit, Yen::ZERO);
    assert_eq!(result.income_margin_current_year, Yen::ZERO);
    assert_eq!(result.prefectural_margin_current_year, Yen::new(9_100));
    assert_eq!(result.municipal_margin_current_year, Yen::new(18_000));
    assert_eq!(result.excess_current_year, Yen::ZERO);
}

#[test]
fn foreign_tax_exceeding_all_limits_creates_excess() {
    // 全限度 132,100 を超える 150,000 → 超過額 17,900。
    let result = base(150_000);
    assert_eq!(result.income_tax_credit, Yen::new(100_000));
    assert_eq!(result.reconstruction_tax_credit, Yen::new(2_100));
    assert_eq!(result.prefectural_tax_credit, Yen::new(12_000));
    assert_eq!(result.municipal_tax_credit, Yen::new(18_000));
    assert_eq!(result.excess_current_year, Yen::new(17_900));
    assert_eq!(result.income_margin_current_year, Yen::ZERO);
    assert_eq!(result.prefectural_margin_current_year, Yen::ZERO);
    assert_eq!(result.municipal_margin_current_year, Yen::ZERO);
}

#[test]
fn designated_city_and_overseas_local_rates() {
    let designated = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        50_000,
        LocalTaxResidence::DesignatedCity,
        &[],
    ))
    .unwrap();
    assert_eq!(designated.prefectural_tax_limit, Yen::new(6_000));
    assert_eq!(designated.municipal_tax_limit, Yen::new(24_000));
    assert_eq!(designated.local_tax_limit, Yen::new(30_000));

    let overseas = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        50_000,
        LocalTaxResidence::OverseasOnNextJanuaryFirst,
        &[],
    ))
    .unwrap();
    assert_eq!(overseas.prefectural_tax_limit, Yen::ZERO);
    assert_eq!(overseas.municipal_tax_limit, Yen::ZERO);
    assert_eq!(overseas.local_tax_limit, Yen::ZERO);
}

#[test]
fn foreign_income_is_capped_at_total_income() {
    let result = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        8_000_000,
        50_000,
        LocalTaxResidence::NonDesignatedCity,
        &[],
    ))
    .unwrap();
    assert_eq!(result.adjusted_foreign_income, Yen::new(6_000_000));
    assert_eq!(result.income_tax_limit, Yen::new(200_000));
    assert_eq!(result.reconstruction_tax_limit, Yen::new(4_200));
}

#[test]
fn zero_total_income_gives_zero_limits() {
    let result = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        0,
        1_000_000,
        50_000,
        LocalTaxResidence::NonDesignatedCity,
        &[],
    ))
    .unwrap();
    assert_eq!(result.adjusted_foreign_income, Yen::ZERO);
    assert_eq!(result.income_tax_limit, Yen::ZERO);
    assert_eq!(result.reconstruction_tax_limit, Yen::ZERO);
    assert_eq!(result.local_tax_limit, Yen::ZERO);
    assert_eq!(result.income_tax_credit, Yen::ZERO);
    assert_eq!(result.excess_current_year, Yen::new(50_000));
}

#[test]
fn prior_income_margin_offsets_current_excess_oldest_first() {
    let carryovers = [
        carryover(2025, 0, 25_000, 5_000, 5_000),
        carryover(2024, 0, 30_000, 0, 0),
    ];
    // 全限度 132,100 + 40,000 = 172,100 → 超過額 40,000。
    let result = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        172_100,
        LocalTaxResidence::NonDesignatedCity,
        &carryovers,
    ))
    .unwrap();
    assert_eq!(result.excess_current_year, Yen::ZERO);
    // 古い 2024 の所得税余裕 30,000 → 2025 の 10,000 の順に充当。
    assert_eq!(result.carried_income_tax_credit, Yen::new(40_000));
    assert_eq!(result.carried_prefectural_tax_credit, Yen::ZERO);
    assert_eq!(result.carried_municipal_tax_credit, Yen::ZERO);
    assert_eq!(result.carryover_used.len(), 2);
    assert_eq!(result.carryover_used[0].year, year(2024));
    assert_eq!(result.carryover_used[0].income_tax, Yen::new(30_000));
    assert_eq!(result.carryover_used[1].year, year(2025));
    assert_eq!(result.carryover_used[1].income_tax, Yen::new(10_000));
    // 2025 の残り（所得税余裕 15,000・道府県 5,000・市町村 5,000）は翌年へ。
    let row_2025 = result
        .carryover_out
        .iter()
        .find(|row| row.year == year(2025))
        .unwrap();
    assert_eq!(row_2025.income_margin, Yen::new(15_000));
    assert_eq!(row_2025.prefectural_margin, Yen::new(5_000));
    assert_eq!(row_2025.municipal_margin, Yen::new(5_000));
    assert!(
        !result
            .carryover_out
            .iter()
            .any(|row| row.year == year(2024))
    );
}

#[test]
fn prior_excess_offsets_current_income_margin() {
    // 当年 F = 60,000 → 所得税余裕 40,000、地方余裕は各全額。
    // 前年超過額 30,000 を所得税余裕へ充当 → 残りの所得税余裕 10,000。
    let carryovers = [carryover(2025, 30_000, 0, 0, 0)];
    let result = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        60_000,
        LocalTaxResidence::NonDesignatedCity,
        &carryovers,
    ))
    .unwrap();
    assert_eq!(result.income_tax_credit, Yen::new(60_000));
    assert_eq!(result.carried_income_tax_credit, Yen::new(30_000));
    assert_eq!(result.income_margin_current_year, Yen::new(10_000));
    assert_eq!(result.prefectural_margin_current_year, Yen::new(12_000));
    assert_eq!(result.municipal_margin_current_year, Yen::new(18_000));
    assert_eq!(result.carryover_used.len(), 1);
    assert_eq!(result.carryover_used[0].year, year(2025));
    assert_eq!(result.carryover_used[0].income_tax, Yen::new(30_000));
    assert!(
        result
            .carryover_out
            .iter()
            .all(|row| row.year != year(2025))
    );
}

#[test]
fn prior_excess_beyond_income_margin_offsets_local_margins() {
    // 当年 F = 60,000（所得税余裕 40,000）。前年超過額 55,000 →
    // 所得税余裕 40,000 に充当、残り 15,000 を道府県余裕 12,000 → 市町村余裕 3,000 に充当。
    let carryovers = [carryover(2025, 55_000, 0, 0, 0)];
    let result = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        60_000,
        LocalTaxResidence::NonDesignatedCity,
        &carryovers,
    ))
    .unwrap();
    assert_eq!(result.carried_income_tax_credit, Yen::new(40_000));
    assert_eq!(result.carried_prefectural_tax_credit, Yen::new(12_000));
    assert_eq!(result.carried_municipal_tax_credit, Yen::new(3_000));
    assert_eq!(result.income_margin_current_year, Yen::ZERO);
    assert_eq!(result.prefectural_margin_current_year, Yen::ZERO);
    assert_eq!(result.municipal_margin_current_year, Yen::new(15_000));
}

#[test]
fn oldest_year_expires_after_use() {
    // tax_year − 3 = 2023。当年超過額 20,000 を充当しても残りは翌年へ残さない。
    let carryovers = [carryover(2023, 0, 50_000, 0, 0)];
    let result = calculate_foreign_tax_credit(&input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        152_100,
        LocalTaxResidence::NonDesignatedCity,
        &carryovers,
    ))
    .unwrap();
    assert_eq!(result.carried_income_tax_credit, Yen::new(20_000));
    assert_eq!(result.excess_current_year, Yen::ZERO);
    assert!(
        !result
            .carryover_out
            .iter()
            .any(|row| row.year == year(2023))
    );
}

#[test]
fn carryover_validation_errors() {
    let empty = [carryover(2025, 0, 0, 0, 0)];
    assert_eq!(
        calculate_foreign_tax_credit(&input(
            200_000,
            4_200,
            6_000_000,
            3_000_000,
            50_000,
            LocalTaxResidence::NonDesignatedCity,
            &empty,
        ))
        .unwrap_err(),
        TaxError::ForeignTaxCarryoverEmpty(2025)
    );
    let old = [carryover(2022, 100, 0, 0, 0)];
    assert_eq!(
        calculate_foreign_tax_credit(&input(
            200_000,
            4_200,
            6_000_000,
            3_000_000,
            50_000,
            LocalTaxResidence::NonDesignatedCity,
            &old,
        ))
        .unwrap_err(),
        TaxError::ForeignTaxCarryoverOutOfRange {
            year: 2022,
            tax_year: 2026,
        }
    );
    let duplicate = [carryover(2025, 100, 0, 0, 0), carryover(2025, 200, 0, 0, 0)];
    assert_eq!(
        calculate_foreign_tax_credit(&input(
            200_000,
            4_200,
            6_000_000,
            3_000_000,
            50_000,
            LocalTaxResidence::NonDesignatedCity,
            &duplicate,
        ))
        .unwrap_err(),
        TaxError::ForeignTaxCarryoverDuplicate(2025)
    );
    let negative = [carryover(2025, -1, 0, 0, 0)];
    assert_eq!(
        calculate_foreign_tax_credit(&input(
            200_000,
            4_200,
            6_000_000,
            3_000_000,
            50_000,
            LocalTaxResidence::NonDesignatedCity,
            &negative,
        ))
        .unwrap_err(),
        TaxError::NegativeAmount {
            field: "excess",
            value: Yen::new(-1),
        }
    );
}

#[test]
fn unsupported_tax_year_is_error() {
    let mut input = input(
        200_000,
        4_200,
        6_000_000,
        3_000_000,
        50_000,
        LocalTaxResidence::NonDesignatedCity,
        &[],
    );
    input.tax_year = year(2024);
    assert_eq!(
        calculate_foreign_tax_credit(&input).unwrap_err(),
        TaxError::UnsupportedTaxYear(2024)
    );
}

#[test]
fn result_has_sources_and_assumptions() {
    let result = base(50_000);
    assert_ne!(result.sources.len(), 0);
    assert!(result.sources.iter().all(|s| s.checked == "2026-12-25"));
    assert_ne!(result.assumptions.len(), 0);
    assert_ne!(result.disclaimer, "");
    let laws: std::collections::BTreeSet<&str> = result.sources.iter().map(|s| s.law).collect();
    assert_eq!(laws.len(), result.sources.len());
}
