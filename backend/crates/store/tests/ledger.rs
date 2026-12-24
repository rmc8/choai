//! `ledger` リポジトリの統合テスト。

#![allow(
    clippy::panic_in_result_fn,
    clippy::unwrap_used,
    reason = "テストでは unwrap と assert で失敗を表す"
)]

use choai_core::{
    Account, AccountCategory, FiscalYearStatus, IsoDate, JournalLine, NewJournal, OpeningBalance,
    Side, TaxCategory, TaxYear, VerifyCode, Yen,
};
use choai_store::{Db, StoreError};

fn year_2025() -> TaxYear {
    TaxYear::new(2025).unwrap()
}

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn account(code: &str, name: &str, category: AccountCategory) -> Account {
    Account::new(code, name, category).unwrap()
}

fn setup(db: &Db) {
    db.create_fiscal_year(year_2025()).unwrap();
    for account in [
        account("1001", "現金", AccountCategory::Asset),
        account("2001", "買掛金", AccountCategory::Liability),
        account("3001", "元入金", AccountCategory::Equity),
        account("4001", "売上", AccountCategory::Revenue),
        account("5001", "仕入", AccountCategory::Expense),
    ] {
        db.insert_account(&account).unwrap();
    }
}

fn opening(code: &str, side: Side, amount: i64) -> OpeningBalance {
    OpeningBalance {
        fiscal_year: year_2025(),
        account_code: code.to_owned(),
        side,
        amount: Yen::new(amount),
    }
}

fn journal_input(date_value: &str, description: &str, amount: i64) -> NewJournal {
    NewJournal {
        date: date(date_value),
        description: description.to_owned(),
        counterparty: Some("取引先".to_owned()),
        source: "manual".to_owned(),
        lines: vec![
            JournalLine {
                side: Side::Debit,
                account_code: "1001".to_owned(),
                amount: Yen::new(amount),
                tax_category: TaxCategory::OutOfScope,
            },
            JournalLine {
                side: Side::Credit,
                account_code: "4001".to_owned(),
                amount: Yen::new(amount),
                tax_category: TaxCategory::TaxableSale10,
            },
        ],
    }
}

fn purchase_input(date_value: &str, amount: i64) -> NewJournal {
    NewJournal {
        date: date(date_value),
        description: "仕入".to_owned(),
        counterparty: None,
        source: "manual".to_owned(),
        lines: vec![
            JournalLine {
                side: Side::Debit,
                account_code: "5001".to_owned(),
                amount: Yen::new(amount),
                tax_category: TaxCategory::TaxablePurchase10,
            },
            JournalLine {
                side: Side::Credit,
                account_code: "2001".to_owned(),
                amount: Yen::new(amount),
                tax_category: TaxCategory::OutOfScope,
            },
        ],
    }
}

#[test]
fn fiscal_year_lifecycle() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let created = db.create_fiscal_year(year_2025())?;
    assert_eq!(created.status, FiscalYearStatus::Open);
    assert!(matches!(
        db.create_fiscal_year(year_2025()),
        Err(StoreError::FiscalYearAlreadyExists(2025))
    ));
    assert_eq!(db.get_fiscal_year(year_2025())?.unwrap().year.year(), 2025);
    assert_eq!(db.list_fiscal_years()?.len(), 1);
    let closed = db.set_fiscal_year_status(year_2025(), FiscalYearStatus::Closed)?;
    assert_eq!(closed.status, FiscalYearStatus::Closed);
    let reopened = db.set_fiscal_year_status(year_2025(), FiscalYearStatus::Open)?;
    assert_eq!(reopened.status, FiscalYearStatus::Open);
    let missing = TaxYear::new(2026).unwrap();
    assert!(matches!(
        db.set_fiscal_year_status(missing, FiscalYearStatus::Closed),
        Err(StoreError::FiscalYearNotFound(2026))
    ));
    Ok(())
}

#[test]
fn account_crud_and_in_use() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.create_fiscal_year(year_2025())?;
    let cash = account("1001", "現金", AccountCategory::Asset);
    db.insert_account(&cash)?;
    assert!(matches!(
        db.insert_account(&cash),
        Err(StoreError::AccountAlreadyExists(_))
    ));
    let renamed = db.update_account_name("1001", "現金・預金")?;
    assert_eq!(renamed.name, "現金・預金");
    assert_eq!(db.get_account("1001")?.unwrap().name, "現金・預金");
    assert_eq!(db.list_accounts()?.len(), 1);

    db.insert_account(&account("4001", "売上", AccountCategory::Revenue))?;
    db.create_journal(&journal_input("2025-03-01", "売上", 10_000))?;
    assert!(matches!(
        db.delete_account("1001"),
        Err(StoreError::AccountInUse(_))
    ));
    assert!(matches!(
        db.delete_account("1099"),
        Err(StoreError::AccountNotFound(_))
    ));
    let unused = account("1099", "未使用", AccountCategory::Asset);
    db.insert_account(&unused)?;
    db.delete_account("1099")?;
    assert!(db.get_account("1099")?.is_none());
    Ok(())
}

#[test]
fn opening_balances_replace_and_rollback() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let first = [
        opening("1001", Side::Debit, 100_000),
        opening("3001", Side::Credit, 100_000),
    ];
    db.set_opening_balances(year_2025(), &first)?;
    assert_eq!(db.list_opening_balances(year_2025())?.len(), 2);

    let invalid = [
        opening("1001", Side::Debit, 100_000),
        opening("3001", Side::Credit, 90_000),
    ];
    assert!(matches!(
        db.set_opening_balances(year_2025(), &invalid),
        Err(StoreError::Ledger(_))
    ));
    assert_eq!(db.list_opening_balances(year_2025())?.len(), 2);

    let replacement = [
        opening("1001", Side::Debit, 50_000),
        opening("3001", Side::Credit, 50_000),
    ];
    db.set_opening_balances(year_2025(), &replacement)?;
    let rows = db.list_opening_balances(year_2025())?;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].amount, Yen::new(50_000));

    db.set_opening_balances(year_2025(), &[])?;
    assert_eq!(db.list_opening_balances(year_2025())?.len(), 0);

    let unknown = [
        opening("1001", Side::Debit, 1),
        opening("8888", Side::Credit, 1),
    ];
    assert!(matches!(
        db.set_opening_balances(year_2025(), &unknown),
        Err(StoreError::AccountNotFound(_))
    ));
    Ok(())
}

#[test]
fn journal_crud_audit_and_duplicate_hash() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let created = db.create_journal(&journal_input("2025-03-01", "売上", 50_000))?;
    assert_eq!(created.fiscal_year.year(), 2025);
    assert_eq!(created.lines.len(), 2);
    assert_eq!(created.content_hash.len(), 64);
    assert_eq!(db.get_journal(created.id)?.unwrap(), created);

    assert!(matches!(
        db.create_journal(&journal_input("2025-03-01", "売上", 50_000)),
        Err(StoreError::DuplicateContentHash(_))
    ));

    let updated = db.update_journal(
        created.id,
        &journal_input("2025-03-02", "売上（訂正）", 60_000),
        Some("金額訂正"),
    )?;
    assert_eq!(updated.description, "売上（訂正）");
    let audit = db.journal_audit(created.id)?;
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].reason.as_deref(), Some("金額訂正"));
    let before: serde_json::Value = serde_json::from_str(&audit[0].before_json)?;
    let after: serde_json::Value = serde_json::from_str(&audit[0].after_json)?;
    assert_eq!(before["description"], "売上");
    assert_eq!(after["description"], "売上（訂正）");

    db.delete_journal(created.id, None)?;
    assert!(db.get_journal(created.id)?.is_none());
    let audit = db.journal_audit(created.id)?;
    assert_eq!(audit.len(), 2);
    assert_eq!(audit[1].action, choai_store::AuditAction::Delete);
    assert_eq!(audit[1].after_json, "null");

    assert!(matches!(
        db.delete_journal(9999, None),
        Err(StoreError::JournalNotFound(9999))
    ));
    Ok(())
}

#[test]
fn closed_fiscal_year_rejects_writes() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let created = db.create_journal(&journal_input("2025-03-01", "売上", 50_000))?;
    db.set_fiscal_year_status(year_2025(), FiscalYearStatus::Closed)?;

    assert!(matches!(
        db.create_journal(&journal_input("2025-03-02", "売上2", 10_000)),
        Err(StoreError::FiscalYearClosed(2025))
    ));
    assert!(matches!(
        db.update_journal(
            created.id,
            &journal_input("2025-03-03", "訂正", 60_000),
            None
        ),
        Err(StoreError::FiscalYearClosed(2025))
    ));
    assert!(matches!(
        db.delete_journal(created.id, None),
        Err(StoreError::FiscalYearClosed(2025))
    ));
    let openings = [
        opening("1001", Side::Debit, 10),
        opening("3001", Side::Credit, 10),
    ];
    assert!(matches!(
        db.set_opening_balances(year_2025(), &openings),
        Err(StoreError::FiscalYearClosed(2025))
    ));
    Ok(())
}

#[test]
fn reports_match_expected_values() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let openings = [
        opening("1001", Side::Debit, 100_000),
        opening("3001", Side::Credit, 100_000),
    ];
    db.set_opening_balances(year_2025(), &openings)?;
    db.create_journal(&purchase_input("2025-03-01", 30_000))?;
    db.create_journal(&journal_input("2025-04-01", "売上", 50_000))?;

    let tb = db.trial_balance(year_2025())?;
    assert!(tb.is_balanced());
    assert_eq!(tb.total_debit, Yen::new(180_000));
    assert_eq!(tb.total_credit, Yen::new(180_000));

    let pl = db.profit_and_loss(year_2025())?;
    assert_eq!(pl.total_revenue, Yen::new(50_000));
    assert_eq!(pl.total_expense, Yen::new(30_000));
    assert_eq!(pl.net_income, Yen::new(20_000));

    let bs = db.balance_sheet(year_2025())?;
    assert_eq!(bs.total_assets, Yen::new(150_000));
    assert_eq!(bs.total_liabilities, Yen::new(30_000));
    assert_eq!(bs.total_equity, Yen::new(100_000));
    assert_eq!(bs.total_assets, bs.total_liabilities_and_equity);

    let gl = db.general_ledger(year_2025(), "1001")?;
    assert_eq!(gl.entries.len(), 1);
    assert_eq!(gl.closing_balance, Yen::new(150_000));
    assert!(matches!(
        db.general_ledger(year_2025(), "9999"),
        Err(StoreError::AccountNotFound(_))
    ));

    let book = db.journal_book(year_2025())?;
    assert_eq!(book.journals.len(), 2);
    assert_eq!(book.journals[0].date, date("2025-03-01"));
    assert_eq!(book.total_debit, Yen::new(80_000));
    assert_eq!(book.total_credit, Yen::new(80_000));
    Ok(())
}

#[test]
fn list_journals_orders_and_requires_year() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let second = db.create_journal(&journal_input("2025-04-01", "2", 20_000))?;
    let first = db.create_journal(&journal_input("2025-03-01", "1", 10_000))?;
    let journals = db.list_journals(year_2025())?;
    assert_eq!(journals[0].id, first.id);
    assert_eq!(journals[1].id, second.id);
    let other = TaxYear::new(2026).unwrap();
    assert!(matches!(
        db.list_journals(other),
        Err(StoreError::FiscalYearNotFound(2026))
    ));
    Ok(())
}

#[test]
fn verify_ledger_is_clean_for_valid_data() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let openings = [
        opening("1001", Side::Debit, 100_000),
        opening("3001", Side::Credit, 100_000),
    ];
    db.set_opening_balances(year_2025(), &openings)?;
    db.create_journal(&journal_input("2025-03-01", "売上", 50_000))?;
    let report = db.verify_ledger()?;
    assert!(report.is_ok(), "{report:?}");
    Ok(())
}

#[test]
fn verify_ledger_detects_orphan_line_and_audit_trigger() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    db.with_conn(|conn| {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        conn.execute(
            "INSERT INTO journal_lines (journal_id, line_no, side, account_code, amount, tax_category)
             VALUES (999, 1, 'debit', '1001', 100, 'out_of_scope')",
            [],
        )?;
        conn.execute_batch(
            "DROP TRIGGER trg_journal_audit_log_no_update;
             PRAGMA foreign_keys = ON;",
        )?;
        Ok(())
    })?;
    let report = db.verify_ledger()?;
    let codes: Vec<VerifyCode> = report.issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&VerifyCode::OrphanJournalLine), "{report:?}");
    assert!(
        codes.contains(&VerifyCode::AuditTriggerMissing),
        "{report:?}"
    );
    Ok(())
}

#[test]
fn verify_ledger_detects_invalid_audit_row() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO journal_audit_log (journal_id, action, before_json, after_json, reason, occurred_at)
             VALUES (1, 'update', 'null', '{\"id\":1}', NULL, '2026-01-01T00:00:00.000Z')",
            [],
        )?;
        Ok(())
    })?;
    let report = db.verify_ledger()?;
    assert!(
        report
            .issues
            .iter()
            .any(|i| i.code == VerifyCode::AuditInvalid)
    );
    Ok(())
}
