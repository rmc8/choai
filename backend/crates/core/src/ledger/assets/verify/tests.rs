use super::*;
use crate::IsoDate;
use crate::ledger::AccountCategory;
use crate::ledger::assets::types::{AssetClass, DepreciationMethod, FixedAsset};
use crate::ledger::{FiscalYearStatus, VerifyCode};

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

fn fiscal_years() -> Vec<FiscalYear> {
    vec![
        FiscalYear {
            year: year(2025),
            status: FiscalYearStatus::Open,
        },
        FiscalYear {
            year: year(2026),
            status: FiscalYearStatus::Open,
        },
    ]
}

fn asset(id: i64, cost: i64) -> FixedAsset {
    FixedAsset {
        id,
        name: "パソコン".to_owned(),
        class: AssetClass::ToolsFixtures,
        acquisition_date: date("2025-01-01"),
        service_start_date: date("2025-01-01"),
        acquisition_cost: Yen::new(cost),
        useful_life_years: Some(4),
        method: Some(DepreciationMethod::StraightLine),
        policy: ExpensePolicy::Depreciable,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: "1001".to_owned(),
        accumulated_depreciation_account_code: Some("1002".to_owned()),
        depreciation_expense_account_code: "5001".to_owned(),
    }
}

fn posts_for(asset: &FixedAsset, years: &[i32]) -> Vec<DepreciationPost> {
    years
        .iter()
        .enumerate()
        .filter_map(|(index, year_value)| {
            depreciation_schedule(asset, year(*year_value))
                .unwrap()
                .into_iter()
                .find(|entry| entry.fiscal_year == year(*year_value))
                .map(|entry| DepreciationPost {
                    entry,
                    journal_id: Some(i64::try_from(index + 1).unwrap()),
                })
        })
        .collect()
}

fn codes(issues: &[VerifyIssue]) -> Vec<VerifyCode> {
    issues.iter().map(|issue| issue.code).collect()
}

#[test]
fn valid_asset_and_posts_are_clean() {
    let asset = asset(1, 400_000);
    let posts = posts_for(&asset, &[2025, 2026]);
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[asset], &posts);
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn reports_invalid_fields_and_accounts() {
    let mut invalid = asset(1, 400_000);
    invalid.name = String::new();
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[invalid], &[]);
    assert_eq!(codes(&issues), vec![VerifyCode::AssetInvalidField]);

    let mut unknown = asset(2, 400_000);
    unknown.asset_account_code = "9999".to_owned();
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[unknown], &[]);
    assert_eq!(codes(&issues), vec![VerifyCode::AssetUnknownAccount]);

    let mut wrong = asset(3, 400_000);
    wrong.asset_account_code = "4001".to_owned();
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[wrong], &[]);
    assert_eq!(codes(&issues), vec![VerifyCode::AssetAccountCategory]);
}

#[test]
fn reports_method_and_policy_errors() {
    let mut building = asset(1, 1_000_000);
    building.class = AssetClass::Building;
    building.method = Some(DepreciationMethod::DecliningBalance);
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[building], &[]);
    assert_eq!(codes(&issues), vec![VerifyCode::AssetMethodNotAllowed]);

    let mut immediate = asset(2, 100_000);
    immediate.policy = ExpensePolicy::ImmediateExpense;
    immediate.useful_life_years = None;
    immediate.method = None;
    immediate.accumulated_depreciation_account_code = None;
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[immediate], &[]);
    assert_eq!(codes(&issues), vec![VerifyCode::AssetPolicyNotAllowed]);
}

#[test]
fn reports_small_special_limit() {
    let mut assets = Vec::new();
    for id in 1..=13 {
        let mut a = asset(id, 250_000);
        a.policy = ExpensePolicy::SmallBusinessSpecial;
        a.useful_life_years = None;
        a.method = None;
        a.accumulated_depreciation_account_code = None;
        assets.push(a);
    }
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &assets, &[]);
    assert_eq!(
        codes(&issues),
        vec![VerifyCode::AssetSmallSpecialLimitExceeded]
    );
}

#[test]
fn reports_depreciation_errors() {
    let asset = asset(1, 400_000);
    let mut posts = posts_for(&asset, &[2025]);
    posts[0].entry.depreciation = Yen::new(150_000);
    posts[0].entry.closing_book_value = Yen::new(250_000);
    let issues = verify_asset_records(
        &accounts(),
        &fiscal_years(),
        std::slice::from_ref(&asset),
        &posts,
    );
    assert!(codes(&issues).contains(&VerifyCode::DepreciationMismatch));

    let mut missing_journal = posts_for(&asset, &[2025]);
    missing_journal[0].journal_id = None;
    let issues = verify_asset_records(
        &accounts(),
        &fiscal_years(),
        std::slice::from_ref(&asset),
        &missing_journal,
    );
    assert!(codes(&issues).contains(&VerifyCode::DepreciationJournalMissing));

    let mut unknown_year = posts_for(&asset, &[2025]);
    unknown_year[0].entry.fiscal_year = year(2024);
    let issues = verify_asset_records(
        &accounts(),
        &fiscal_years(),
        std::slice::from_ref(&asset),
        &unknown_year,
    );
    assert!(codes(&issues).contains(&VerifyCode::DepreciationUnknownFiscalYear));

    let orphan = posts_for(&asset, &[2025]);
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[], &orphan);
    assert!(codes(&issues).contains(&VerifyCode::DepreciationOrphan));

    let mut over = posts_for(&asset, &[2025]);
    over[0].entry.depreciation = Yen::new(400_000);
    over[0].entry.closing_book_value = Yen::ZERO;
    let issues = verify_asset_records(&accounts(), &fiscal_years(), &[asset], &over);
    assert!(codes(&issues).contains(&VerifyCode::DepreciationOverDepreciated));
}
