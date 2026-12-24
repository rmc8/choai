//! `choai verify` の CLI 統合テスト。

#![allow(clippy::panic_in_result_fn, reason = "テストでは assert で失敗を表す")]

use std::process::{Command, Output};

use choai_core::ledger::assets::{AssetClass, DepreciationMethod, ExpensePolicy, NewFixedAsset};
use choai_core::{Account, AccountCategory, IsoDate, TaxYear, Yen};
use choai_store::Db;
use tempfile::TempDir;

fn temp_db() -> Result<(TempDir, std::path::PathBuf), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let path = dir.path().join("choai.db");
    let db = Db::open(&path)?;
    drop(db);
    Ok((dir, path))
}

fn run(args: &[&str]) -> Result<Output, Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args(args)
        .output()?;
    Ok(output)
}

#[test]
fn verify_ok_exits_zero() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    let output = run(&["verify", "--db", path.to_str().unwrap()])?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("OK:"), "{stdout}");
    Ok(())
}

#[test]
fn verify_json_reports_empty_issues() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    let output = run(&["verify", "--db", path.to_str().unwrap(), "--json"])?;
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(value["issues"], serde_json::json!([]));
    Ok(())
}

#[test]
fn verify_detects_issue_and_exits_one() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    let db = Db::open(&path)?;
    db.with_conn(|conn| {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
        conn.execute(
            "INSERT INTO journal_lines (journal_id, line_no, side, account_code, amount, tax_category)
             VALUES (999, 1, 'debit', '1001', 100, 'out_of_scope')",
            [],
        )?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        Ok(())
    })?;
    drop(db);

    let output = run(&["verify", "--db", path.to_str().unwrap()])?;
    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("[orphan_journal_line]"), "{stdout}");

    let json_output = run(&["verify", "--db", path.to_str().unwrap(), "--json"])?;
    assert_eq!(json_output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&json_output.stdout)?;
    let issues = value["issues"].as_array().expect("issues array");
    assert!(
        issues
            .iter()
            .any(|issue| issue["code"] == "orphan_journal_line")
    );
    Ok(())
}

#[test]
fn missing_file_and_bad_args_exit_two() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let missing = dir.path().join("missing.db");
    let output = run(&["verify", "--db", missing.to_str().unwrap()])?;
    assert_eq!(output.status.code(), Some(2));
    assert!(!missing.exists());
    let stderr = String::from_utf8(output.stderr)?;
    assert!(stderr.contains("見つかりません"), "{stderr}");

    let no_args = run(&[])?;
    assert_eq!(no_args.status.code(), Some(2));

    let unknown = run(&["unknown"])?;
    assert_eq!(unknown.status.code(), Some(2));

    let unknown_flag = run(&["verify", "--wat"])?;
    assert_eq!(unknown_flag.status.code(), Some(2));

    let missing_db_value = run(&["verify", "--db"])?;
    assert_eq!(missing_db_value.status.code(), Some(2));
    Ok(())
}

#[test]
fn help_exits_zero() -> Result<(), Box<dyn std::error::Error>> {
    let output = run(&["--help"])?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("choai verify"), "{stdout}");
    Ok(())
}

#[test]
fn verify_detects_missing_depreciation_journal() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    let db = Db::open(&path)?;
    let year = TaxYear::new(2025)?;
    db.create_fiscal_year(year)?;
    for account in [
        Account::new("1001", "工具器具備品", AccountCategory::Asset)?,
        Account::new("1002", "減価償却累計額", AccountCategory::Asset)?,
        Account::new("5001", "減価償却費", AccountCategory::Expense)?,
    ] {
        db.insert_account(&account)?;
    }
    let date = IsoDate::new("2025-01-01")?;
    let asset = db.create_fixed_asset(&NewFixedAsset {
        name: "パソコン".to_owned(),
        class: AssetClass::ToolsFixtures,
        acquisition_date: date.clone(),
        service_start_date: date,
        acquisition_cost: Yen::new(400_000),
        useful_life_years: Some(4),
        method: Some(DepreciationMethod::StraightLine),
        policy: ExpensePolicy::Depreciable,
        is_short_life: false,
        is_for_leasing: false,
        asset_account_code: "1001".to_owned(),
        accumulated_depreciation_account_code: Some("1002".to_owned()),
        depreciation_expense_account_code: "5001".to_owned(),
    })?;
    let summary = db.post_depreciation(year)?;
    assert_eq!(summary.posted.len(), 1);
    db.delete_journal(summary.posted[0].journal_id, None)?;
    assert_eq!(asset.id, 1);
    drop(db);

    let output = run(&["verify", "--db", path.to_str().unwrap(), "--json"])?;
    assert_eq!(output.status.code(), Some(1));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout)?;
    let issues = value["issues"].as_array().expect("issues array");
    assert!(
        issues
            .iter()
            .any(|issue| issue["code"] == "depreciation_journal_missing"),
        "{value}"
    );
    Ok(())
}
