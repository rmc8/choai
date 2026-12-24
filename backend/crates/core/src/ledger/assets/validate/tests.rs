use super::*;
use crate::ledger::Account;
use crate::ledger::assets::types::AssetClass;

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
}

fn accounts() -> Vec<Account> {
    vec![
        Account::new("1001", "工具器具備品", AccountCategory::Asset).unwrap(),
        Account::new("1002", "減価償却累計額", AccountCategory::Asset).unwrap(),
        Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
        Account::new("5001", "減価償却費", AccountCategory::Expense).unwrap(),
    ]
}

fn base(policy: ExpensePolicy) -> NewFixedAsset {
    NewFixedAsset {
        name: "パソコン".to_owned(),
        class: AssetClass::ToolsFixtures,
        acquisition_date: date("2025-01-01"),
        service_start_date: date("2025-01-01"),
        acquisition_cost: Yen::new(200_000),
        useful_life_years: if policy == ExpensePolicy::Depreciable {
            Some(4)
        } else {
            None
        },
        method: if policy == ExpensePolicy::Depreciable {
            Some(DepreciationMethod::StraightLine)
        } else {
            None
        },
        policy,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: "1001".to_owned(),
        accumulated_depreciation_account_code: Some("1002".to_owned()),
        depreciation_expense_account_code: "5001".to_owned(),
    }
}

fn fixed(id: i64, policy: ExpensePolicy, cost: i64, service: &str) -> FixedAsset {
    let input = base(policy);
    FixedAsset {
        id,
        name: input.name,
        class: input.class,
        acquisition_date: date("2025-01-01"),
        service_start_date: date(service),
        acquisition_cost: Yen::new(cost),
        useful_life_years: input.useful_life_years,
        method: input.method,
        policy,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: input.asset_account_code,
        accumulated_depreciation_account_code: if policy == ExpensePolicy::Depreciable {
            input.accumulated_depreciation_account_code
        } else {
            None
        },
        depreciation_expense_account_code: input.depreciation_expense_account_code,
    }
}

#[test]
fn accepts_normal_straight_line() {
    let input = base(ExpensePolicy::Depreciable);
    validate_asset(&input, &accounts()).unwrap();
}

#[test]
fn accepts_declining_balance_from_2012() {
    let mut input = base(ExpensePolicy::Depreciable);
    input.acquisition_date = date("2012-04-01");
    input.service_start_date = date("2012-04-01");
    input.method = Some(DepreciationMethod::DecliningBalance);
    validate_asset(&input, &accounts()).unwrap();
}

#[test]
fn rejects_bad_basic_fields() {
    let accounts = accounts();
    let mut input = base(ExpensePolicy::Depreciable);
    input.name = " ".to_owned();
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::InvalidAssetName)
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.name = "あ".repeat(129);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::InvalidAssetName)
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.acquisition_cost = Yen::ZERO;
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::InvalidAcquisitionCost(cost)) if cost == Yen::ZERO
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.service_start_date = date("2024-12-31");
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::InvalidServiceStartDate)
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.acquisition_date = date("2007-03-31");
    input.service_start_date = date("2007-03-31");
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::UnsupportedAcquisitionDate(_))
    ));
}

#[test]
fn rejects_bad_useful_life_and_missing_method() {
    let accounts = accounts();
    for life in [None, Some(1), Some(51)] {
        let mut input = base(ExpensePolicy::Depreciable);
        input.useful_life_years = life;
        let expected = life.unwrap_or(0);
        assert!(matches!(
            validate_asset(&input, &accounts),
            Err(LedgerError::InvalidUsefulLife(value)) if value == expected
        ));
    }
    let mut input = base(ExpensePolicy::Depreciable);
    input.method = None;
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));
}

#[test]
fn rejects_declining_for_building_and_pre_2012() {
    let accounts = accounts();
    let mut input = base(ExpensePolicy::Depreciable);
    input.class = AssetClass::Building;
    input.method = Some(DepreciationMethod::DecliningBalance);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::MethodNotAllowed { .. })
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.class = AssetClass::BuildingEquipment;
    input.acquisition_date = date("2016-03-31");
    input.service_start_date = date("2016-03-31");
    input.method = Some(DepreciationMethod::DecliningBalance);
    validate_asset(&input, &accounts).unwrap();
    input.acquisition_date = date("2016-04-01");
    input.service_start_date = date("2016-04-01");
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::MethodNotAllowed { .. })
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.acquisition_date = date("2012-03-31");
    input.service_start_date = date("2012-03-31");
    input.method = Some(DepreciationMethod::DecliningBalance);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::MethodNotAllowed { .. })
    ));
}

#[test]
fn immediate_expense_rules() {
    let accounts = accounts();
    let mut input = base(ExpensePolicy::ImmediateExpense);
    input.acquisition_cost = Yen::new(99_999);
    input.accumulated_depreciation_account_code = None;
    validate_asset(&input, &accounts).unwrap();

    input.acquisition_cost = Yen::new(100_000);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));

    input.acquisition_cost = Yen::new(200_000);
    input.is_short_life = true;
    validate_asset(&input, &accounts).unwrap();

    input.is_for_leasing = true;
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.is_short_life = true;
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));
}

#[test]
fn small_special_rules() {
    let accounts = accounts();
    let mut input = base(ExpensePolicy::SmallBusinessSpecial);
    input.accumulated_depreciation_account_code = None;
    input.acquisition_date = date("2026-03-31");
    input.service_start_date = date("2026-03-31");
    input.acquisition_cost = Yen::new(299_999);
    validate_asset(&input, &accounts).unwrap();

    input.acquisition_cost = Yen::new(300_000);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::SmallSpecialThresholdExceeded { .. })
    ));

    input.acquisition_date = date("2026-04-01");
    input.service_start_date = date("2026-04-01");
    input.acquisition_cost = Yen::new(399_999);
    validate_asset(&input, &accounts).unwrap();

    input.acquisition_cost = Yen::new(400_000);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::SmallSpecialThresholdExceeded { .. })
    ));

    input.acquisition_date = date("2029-04-01");
    input.service_start_date = date("2029-04-01");
    input.acquisition_cost = Yen::new(200_000);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));

    input.acquisition_date = date("2026-04-01");
    input.service_start_date = date("2026-04-01");
    input.acquisition_cost = Yen::new(99_999);
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));

    input.acquisition_cost = Yen::new(200_000);
    input.is_short_life = true;
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));

    input.is_short_life = false;
    input.is_for_leasing = true;
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));
}

#[test]
fn account_rules() {
    let accounts = accounts();
    let mut input = base(ExpensePolicy::Depreciable);
    input.asset_account_code = "9999".to_owned();
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::AccountNotFound(_))
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.asset_account_code = "4001".to_owned();
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::AccountCategoryMismatch {
            expected: AccountCategory::Asset,
            ..
        })
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.depreciation_expense_account_code = "1001".to_owned();
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::AccountCategoryMismatch {
            expected: AccountCategory::Expense,
            ..
        })
    ));

    let mut input = base(ExpensePolicy::Depreciable);
    input.accumulated_depreciation_account_code = Some("1001".to_owned());
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));

    let mut input = base(ExpensePolicy::ImmediateExpense);
    input.acquisition_cost = Yen::new(50_000);
    input.accumulated_depreciation_account_code = Some("1002".to_owned());
    assert!(matches!(
        validate_asset(&input, &accounts),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));
}

#[test]
fn small_special_threshold_boundaries() {
    assert_eq!(
        small_special_threshold(&date("2026-03-31")).unwrap(),
        Yen::new(300_000)
    );
    assert_eq!(
        small_special_threshold(&date("2026-04-01")).unwrap(),
        Yen::new(400_000)
    );
    assert_eq!(
        small_special_threshold(&date("2029-03-31")).unwrap(),
        Yen::new(400_000)
    );
    assert!(matches!(
        small_special_threshold(&date("2029-04-01")),
        Err(LedgerError::PolicyNotAllowed { .. })
    ));
}

#[test]
fn small_special_limit_by_service_year() {
    let assets = [
        fixed(
            1,
            ExpensePolicy::SmallBusinessSpecial,
            1_000_000,
            "2025-01-01",
        ),
        fixed(
            2,
            ExpensePolicy::SmallBusinessSpecial,
            1_000_000,
            "2025-12-31",
        ),
        fixed(
            3,
            ExpensePolicy::SmallBusinessSpecial,
            1_000_000,
            "2025-06-01",
        ),
    ];
    assert_eq!(
        small_special_total(&assets, year(2025)).unwrap(),
        Yen::new(3_000_000)
    );
    validate_small_special_limit(&assets, year(2025)).unwrap();

    let over = [
        assets[0].clone(),
        assets[1].clone(),
        fixed(
            4,
            ExpensePolicy::SmallBusinessSpecial,
            1_000_001,
            "2025-07-01",
        ),
    ];
    assert!(matches!(
        validate_small_special_limit(&over, year(2025)),
        Err(LedgerError::SmallSpecialLimitExceeded {
            service_year: 2025,
            ..
        })
    ));

    let other_year = [
        assets[0].clone(),
        assets[1].clone(),
        assets[2].clone(),
        fixed(
            5,
            ExpensePolicy::SmallBusinessSpecial,
            1_000_000,
            "2026-01-01",
        ),
    ];
    validate_small_special_limit(&other_year, year(2025)).unwrap();
    assert_eq!(
        small_special_total(&other_year, year(2026)).unwrap(),
        Yen::new(1_000_000)
    );
}
