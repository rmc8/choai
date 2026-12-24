use super::*;
use crate::ledger::assets::types::AssetClass;
fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
}

fn asset(
    class: AssetClass,
    acquired: &str,
    service: &str,
    cost: i64,
    useful_life: Option<u16>,
    method: Option<DepreciationMethod>,
    policy: ExpensePolicy,
) -> FixedAsset {
    FixedAsset {
        id: 1,
        name: "テスト資産".to_owned(),
        class,
        acquisition_date: date(acquired),
        service_start_date: date(service),
        acquisition_cost: Yen::new(cost),
        useful_life_years: useful_life,
        method,
        policy,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: "1001".to_owned(),
        accumulated_depreciation_account_code: Some("1002".to_owned()),
        depreciation_expense_account_code: "5001".to_owned(),
    }
}

fn depreciable(
    acquired: &str,
    service: &str,
    cost: i64,
    useful_life: u16,
    method: DepreciationMethod,
) -> FixedAsset {
    asset(
        AssetClass::ToolsFixtures,
        acquired,
        service,
        cost,
        Some(useful_life),
        Some(method),
        ExpensePolicy::Depreciable,
    )
}

fn amounts(entries: &[DepreciationEntry]) -> Vec<i64> {
    entries
        .iter()
        .map(|entry| entry.depreciation.as_i64())
        .collect()
}

#[test]
fn months_used_counts_service_month() {
    let start = date("2025-07-15");
    assert_eq!(months_used_in_year(&start, year(2024)), 0);
    assert_eq!(months_used_in_year(&start, year(2025)), 6);
    assert_eq!(months_used_in_year(&start, year(2026)), 12);
    assert_eq!(months_used_in_year(&date("2025-12-31"), year(2025)), 1);
    assert_eq!(months_used_in_year(&date("2025-01-01"), year(2025)), 12);
}

#[test]
fn straight_line_ten_years_matches_nta_example() {
    let asset = depreciable(
        "2025-01-01",
        "2025-01-01",
        1_000_000,
        10,
        DepreciationMethod::StraightLine,
    );
    let schedule = depreciation_schedule(&asset, year(2034)).unwrap();
    assert_eq!(schedule.len(), 10);
    assert_eq!(
        amounts(&schedule),
        vec![
            100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 99_999
        ]
    );
    assert_eq!(schedule[9].closing_book_value, Yen::new(1));
}

#[test]
fn straight_line_mid_year_and_ceil() {
    let mid = depreciable(
        "2025-07-01",
        "2025-07-15",
        1_000_000,
        10,
        DepreciationMethod::StraightLine,
    );
    let schedule = depreciation_schedule(&mid, year(2025)).unwrap();
    assert_eq!(schedule[0].depreciation, Yen::new(50_000));
    assert_eq!(schedule[0].months_used, 6);

    let ceil_asset = depreciable(
        "2025-01-01",
        "2025-01-01",
        100_001,
        3,
        DepreciationMethod::StraightLine,
    );
    let schedule = depreciation_schedule(&ceil_asset, year(2025)).unwrap();
    assert_eq!(schedule[0].depreciation, Yen::new(33_401));
}

#[test]
fn declining_balance_ten_years_matches_nta_example() {
    let asset = depreciable(
        "2025-01-01",
        "2025-01-01",
        1_000_000,
        10,
        DepreciationMethod::DecliningBalance,
    );
    let schedule = depreciation_schedule(&asset, year(2034)).unwrap();
    assert_eq!(schedule.len(), 10);
    assert_eq!(
        amounts(&schedule),
        vec![
            200_000, 160_000, 128_000, 102_400, 81_920, 65_536, 65_536, 65_536, 65_536, 65_535
        ]
    );
    assert!(schedule[6].switched_to_revised);
    assert_eq!(schedule[9].closing_book_value, Yen::new(1));
}

#[test]
fn declining_balance_three_years_and_two_years() {
    let three = depreciable(
        "2025-01-01",
        "2025-01-01",
        100_000,
        3,
        DepreciationMethod::DecliningBalance,
    );
    let schedule = depreciation_schedule(&three, year(2027)).unwrap();
    assert_eq!(amounts(&schedule), vec![66_700, 22_212, 11_087]);
    assert!(schedule[2].switched_to_revised);
    assert_eq!(schedule[2].closing_book_value, Yen::new(1));

    let two = depreciable(
        "2025-01-01",
        "2025-01-01",
        100_000,
        2,
        DepreciationMethod::DecliningBalance,
    );
    let schedule = depreciation_schedule(&two, year(2030)).unwrap();
    assert_eq!(amounts(&schedule), vec![99_999]);
    assert_eq!(schedule[0].closing_book_value, Yen::new(1));
}

#[test]
fn declining_balance_mid_year() {
    let asset = depreciable(
        "2025-07-01",
        "2025-07-01",
        1_000_000,
        10,
        DepreciationMethod::DecliningBalance,
    );
    let schedule = depreciation_schedule(&asset, year(2025)).unwrap();
    assert_eq!(schedule[0].depreciation, Yen::new(100_000));
    assert_eq!(schedule[0].months_used, 6);
    assert_eq!(schedule[0].closing_book_value, Yen::new(900_000));
}

#[test]
fn small_assets_expense_in_service_year() {
    let immediate = asset(
        AssetClass::ToolsFixtures,
        "2025-01-01",
        "2025-07-15",
        99_999,
        None,
        None,
        ExpensePolicy::ImmediateExpense,
    );
    let schedule = depreciation_schedule(&immediate, year(2026)).unwrap();
    assert_eq!(schedule.len(), 1);
    assert_eq!(schedule[0].fiscal_year, year(2025));
    assert_eq!(schedule[0].depreciation, Yen::new(99_999));
    assert_eq!(schedule[0].closing_book_value, Yen::ZERO);
    assert_eq!(schedule[0].months_used, 6);
    assert!(schedule[0].method_applied.is_none());

    let special = asset(
        AssetClass::ToolsFixtures,
        "2026-04-01",
        "2026-04-01",
        399_999,
        None,
        None,
        ExpensePolicy::SmallBusinessSpecial,
    );
    let schedule = depreciation_schedule(&special, year(2026)).unwrap();
    assert_eq!(schedule[0].depreciation, Yen::new(399_999));
    assert_eq!(depreciation_for_year(&special, year(2027)).unwrap(), None);
}

#[test]
fn schedule_is_empty_before_service_and_after_fully_depreciated() {
    let asset = depreciable(
        "2025-01-01",
        "2025-01-01",
        100_000,
        2,
        DepreciationMethod::StraightLine,
    );
    assert_eq!(
        depreciation_schedule(&asset, year(2024)).unwrap(),
        Vec::<DepreciationEntry>::new()
    );
    assert_eq!(depreciation_for_year(&asset, year(2027)).unwrap(), None);
    let schedule = depreciation_schedule(&asset, year(2030)).unwrap();
    assert_eq!(amounts(&schedule), vec![50_000, 49_999]);
}

#[test]
fn invalid_declining_asset_errors() {
    let building = asset(
        AssetClass::Building,
        "2025-01-01",
        "2025-01-01",
        1_000_000,
        Some(10),
        Some(DepreciationMethod::DecliningBalance),
        ExpensePolicy::Depreciable,
    );
    assert!(matches!(
        depreciation_schedule(&building, year(2025)),
        Err(LedgerError::MethodNotAllowed { .. })
    ));

    let mut missing = asset(
        AssetClass::ToolsFixtures,
        "2025-01-01",
        "2025-01-01",
        1_000_000,
        None,
        Some(DepreciationMethod::StraightLine),
        ExpensePolicy::Depreciable,
    );
    assert!(matches!(
        depreciation_schedule(&missing, year(2025)),
        Err(LedgerError::InvalidUsefulLife(0))
    ));
    missing.useful_life_years = Some(4);
    missing.method = None;
    assert!(matches!(
        depreciation_schedule(&missing, year(2025)),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));
}
