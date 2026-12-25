//! `ledger-assets` リポジトリの統合テスト。

#![allow(
    clippy::panic_in_result_fn,
    clippy::unwrap_used,
    reason = "テストでは unwrap と assert で失敗を表す"
)]

use choai_core::ledger::assets::{AssetClass, DepreciationMethod, ExpensePolicy, NewFixedAsset};
use choai_core::{
    Account, AccountCategory, FiscalYearStatus, IsoDate, Side, TaxCategory, TaxYear, VerifyCode,
    Yen,
};
use choai_store::{Db, StoreError};

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
}

fn account(code: &str, name: &str, category: AccountCategory) -> Account {
    Account::new(code, name, category).unwrap()
}

fn setup(db: &Db) -> Result<(), StoreError> {
    for year_value in [2025, 2026, 2027] {
        db.create_fiscal_year(year(year_value))?;
    }
    for account in [
        account("1001", "工具器具備品", AccountCategory::Asset),
        account("1002", "減価償却累計額", AccountCategory::Asset),
        account("4001", "売上", AccountCategory::Revenue),
        account("5001", "減価償却費", AccountCategory::Expense),
    ] {
        db.insert_account(&account)?;
    }
    Ok(())
}

fn normal_asset(service: &str, cost: i64, useful_life: u16) -> NewFixedAsset {
    NewFixedAsset {
        name: "パソコン".to_owned(),
        class: AssetClass::ToolsFixtures,
        acquisition_date: date(service),
        service_start_date: date(service),
        acquisition_cost: Yen::new(cost),
        useful_life_years: Some(useful_life),
        method: Some(DepreciationMethod::StraightLine),
        policy: ExpensePolicy::Depreciable,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: "1001".to_owned(),
        accumulated_depreciation_account_code: Some("1002".to_owned()),
        depreciation_expense_account_code: "5001".to_owned(),
    }
}

fn special_asset(service: &str, cost: i64) -> NewFixedAsset {
    NewFixedAsset {
        name: "少額備品".to_owned(),
        class: AssetClass::ToolsFixtures,
        acquisition_date: date(service),
        service_start_date: date(service),
        acquisition_cost: Yen::new(cost),
        useful_life_years: None,
        method: None,
        policy: ExpensePolicy::SmallBusinessSpecial,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: "1001".to_owned(),
        accumulated_depreciation_account_code: None,
        depreciation_expense_account_code: "5001".to_owned(),
    }
}

#[test]
fn schema_version_is_current() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    assert_eq!(db.schema_version()?, 10);
    Ok(())
}

#[test]
fn fixed_asset_crud() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    let created = db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    assert_eq!(created.id, 1);
    assert_eq!(created.name, "パソコン");
    assert_eq!(db.get_fixed_asset(1)?.unwrap(), created);
    assert_eq!(db.list_fixed_assets()?.len(), 1);

    let mut renamed = normal_asset("2025-01-01", 400_000, 4);
    renamed.name = "ノートパソコン".to_owned();
    let updated = db.update_fixed_asset(1, &renamed)?;
    assert_eq!(updated.name, "ノートパソコン");
    assert!(matches!(
        db.update_fixed_asset(99, &renamed),
        Err(StoreError::AssetNotFound(99))
    ));

    db.delete_fixed_asset(1)?;
    assert!(db.get_fixed_asset(1)?.is_none());
    assert!(matches!(
        db.delete_fixed_asset(99),
        Err(StoreError::AssetNotFound(99))
    ));
    Ok(())
}

#[test]
fn small_special_limit_is_enforced_on_create_and_update() -> Result<(), Box<dyn std::error::Error>>
{
    let db = Db::open_in_memory()?;
    setup(&db)?;
    for _ in 0..7 {
        db.create_fixed_asset(&special_asset("2026-04-01", 390_000))?;
    }
    // 7 * 390,000 = 2,730,000. The 8th would make 3,120,000 > 3,000,000.
    assert!(matches!(
        db.create_fixed_asset(&special_asset("2026-04-01", 390_000)),
        Err(StoreError::Ledger(
            choai_core::LedgerError::SmallSpecialLimitExceeded { .. }
        ))
    ));

    let normal = db.create_fixed_asset(&normal_asset("2026-04-01", 390_000, 4))?;
    let mut to_special = special_asset("2026-04-01", 390_000);
    to_special.name = "更新で特例".to_owned();
    assert!(matches!(
        db.update_fixed_asset(normal.id, &to_special),
        Err(StoreError::Ledger(
            choai_core::LedgerError::SmallSpecialLimitExceeded { .. }
        ))
    ));

    // Different service year is not counted in 2026.
    db.create_fixed_asset(&special_asset("2027-04-01", 390_000))?;
    Ok(())
}

#[test]
fn post_depreciation_creates_journals_and_is_idempotent() -> Result<(), Box<dyn std::error::Error>>
{
    let db = Db::open_in_memory()?;
    setup(&db)?;
    let asset = db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    assert_eq!(asset.id, 1);

    let first = db.post_depreciation(year(2025))?;
    assert_eq!(first.posted.len(), 1);
    assert_eq!(first.skipped, 0);
    assert_eq!(first.total_depreciation, Yen::new(100_000));
    let journal_id = first.posted[0].journal_id;
    let journal = db.get_journal(journal_id)?.unwrap();
    assert_eq!(journal.date, date("2025-12-31"));
    assert_eq!(journal.source, "fixed_asset");
    assert!(journal.description.contains("#1"));
    assert_eq!(journal.lines.len(), 2);
    assert!(journal.lines.iter().any(|line| {
        line.side == Side::Debit
            && line.account_code == "5001"
            && line.amount == Yen::new(100_000)
            && line.tax_category == TaxCategory::OutOfScope
    }));
    assert!(journal.lines.iter().any(|line| {
        line.side == Side::Credit
            && line.account_code == "1002"
            && line.amount == Yen::new(100_000)
            && line.tax_category == TaxCategory::OutOfScope
    }));

    let second = db.post_depreciation(year(2025))?;
    assert_eq!(second.posted, Vec::new());
    assert_eq!(second.skipped, 1);
    assert_eq!(second.total_depreciation, Yen::ZERO);

    let posts = db.list_depreciation_posts(year(2025))?;
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].journal_id, Some(journal_id));
    assert_eq!(posts[0].entry.opening_book_value, Yen::new(400_000));
    assert_eq!(posts[0].entry.closing_book_value, Yen::new(300_000));

    let next = db.post_depreciation(year(2026))?;
    assert_eq!(next.posted.len(), 1);
    assert_eq!(next.total_depreciation, Yen::new(100_000));
    assert_ne!(next.posted[0].journal_id, journal_id);

    let issues = db.verify_ledger()?;
    assert!(issues.is_ok(), "{:?}", issues.issues);
    Ok(())
}

#[test]
fn post_depreciation_uses_direct_method_without_accumulated_account()
-> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    let mut input = normal_asset("2025-01-01", 400_000, 4);
    input.accumulated_depreciation_account_code = None;
    let asset = db.create_fixed_asset(&input)?;
    let summary = db.post_depreciation(year(2025))?;
    let journal = db.get_journal(summary.posted[0].journal_id)?.unwrap();
    assert!(journal.lines.iter().any(|line| {
        line.side == Side::Credit && line.account_code == asset.asset_account_code
    }));
    Ok(())
}

#[test]
fn post_depreciation_rolls_back_all_assets_on_failure() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    // Make the second asset's expense account a revenue account (still FK-valid).
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE fixed_assets SET depreciation_expense_account_code = '4001' WHERE id = 2",
            [],
        )?;
        Ok(())
    })?;
    assert!(db.post_depreciation(year(2025)).is_err());
    assert_eq!(db.list_journals(year(2025))?, Vec::new());
    assert_eq!(db.list_depreciation_posts(year(2025))?, Vec::new());
    Ok(())
}

#[test]
fn post_depreciation_rejects_closed_year() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    db.set_fiscal_year_status(year(2025), FiscalYearStatus::Closed)?;
    assert!(matches!(
        db.post_depreciation(year(2025)),
        Err(StoreError::FiscalYearClosed(2025))
    ));
    Ok(())
}

#[test]
fn posted_asset_cannot_be_updated_or_deleted() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    db.post_depreciation(year(2025))?;
    let renamed = normal_asset("2025-01-01", 400_000, 4);
    assert!(matches!(
        db.update_fixed_asset(1, &renamed),
        Err(StoreError::AssetPosted(1))
    ));
    assert!(matches!(
        db.delete_fixed_asset(1),
        Err(StoreError::AssetInUse(1))
    ));
    Ok(())
}

#[test]
fn deleted_journal_is_detected_and_reposted() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    db.create_fixed_asset(&normal_asset("2025-01-01", 400_000, 4))?;
    let summary = db.post_depreciation(year(2025))?;
    let journal_id = summary.posted[0].journal_id;
    db.delete_journal(journal_id, None)?;

    let posts = db.list_depreciation_posts(year(2025))?;
    assert_eq!(posts.len(), 1);
    assert!(posts[0].journal_id.is_none());
    let report = db.verify_ledger()?;
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == VerifyCode::DepreciationJournalMissing)
    );

    let reposted = db.post_depreciation(year(2025))?;
    assert_eq!(reposted.posted.len(), 1);
    assert_eq!(reposted.skipped, 0);
    let journal = db.get_journal(reposted.posted[0].journal_id)?.unwrap();
    assert_eq!(journal.source, "fixed_asset");
    let report = db.verify_ledger()?;
    assert!(report.is_ok(), "{:?}", report.issues);
    Ok(())
}

#[test]
fn immediate_expense_posts_full_cost() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db)?;
    let mut input = special_asset("2025-01-01", 99_999);
    input.policy = ExpensePolicy::ImmediateExpense;
    input.name = "消耗品".to_owned();
    db.create_fixed_asset(&input)?;
    let summary = db.post_depreciation(year(2025))?;
    assert_eq!(summary.total_depreciation, Yen::new(99_999));
    let journal = db.get_journal(summary.posted[0].journal_id)?.unwrap();
    assert!(
        journal
            .lines
            .iter()
            .any(|line| line.side == Side::Debit && line.account_code == "5001")
    );
    let report = db.verify_ledger()?;
    assert!(report.is_ok(), "{:?}", report.issues);
    Ok(())
}
