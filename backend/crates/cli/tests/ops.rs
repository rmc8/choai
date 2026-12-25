//! `choai backup` / `restore` / `export` の CLI 統合テスト。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]

use std::process::{Command, Output};

use choai_core::{Account, AccountCategory, TaxYear};
use choai_store::Db;
use tempfile::TempDir;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_choai"))
        .args(args)
        .output()
        .unwrap()
}

fn seeded_db(dir: &TempDir) -> std::path::PathBuf {
    let path = dir.path().join("choai.db");
    let db = Db::open(&path).unwrap();
    db.create_fiscal_year(TaxYear::new(2025).unwrap()).unwrap();
    db.insert_account(&Account::new("1111", "普通預金", AccountCategory::Asset).unwrap())
        .unwrap();
    drop(db);
    path
}

#[test]
fn backup_restore_round_trip() {
    let dir = TempDir::new().unwrap();
    let db_path = seeded_db(&dir);
    let backup_path = dir.path().join("backup.db");

    let backup = run(&[
        "backup",
        "--db",
        db_path.to_str().unwrap(),
        "--output",
        backup_path.to_str().unwrap(),
    ]);
    assert!(
        backup.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&backup.stderr)
    );
    assert!(backup_path.is_file());
    assert_eq!(
        String::from_utf8(backup.stdout).unwrap().trim(),
        backup_path.to_str().unwrap()
    );
    choai_store::check_backup(&backup_path).unwrap();

    // 既存ファイルへのバックアップは失敗。
    let again = run(&[
        "backup",
        "--db",
        db_path.to_str().unwrap(),
        "--output",
        backup_path.to_str().unwrap(),
    ]);
    assert_eq!(again.status.code(), Some(2));

    // バックアップ後に DB を変更しても、復元で元に戻る。
    {
        let db = Db::open(&db_path).unwrap();
        db.insert_account(&Account::new("1122", "売掛金", AccountCategory::Asset).unwrap())
            .unwrap();
        assert_eq!(db.list_accounts().unwrap().len(), 2);
    }
    let restore = run(&[
        "restore",
        "--db",
        db_path.to_str().unwrap(),
        "--backup",
        backup_path.to_str().unwrap(),
    ]);
    assert!(
        restore.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&restore.stderr)
    );
    {
        let db = Db::open(&db_path).unwrap();
        let accounts = db.list_accounts().unwrap();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].code, "1111");
    }

    // 使用中の DB への復元は排他ロックで拒否される。
    {
        let open = Db::open(&db_path).unwrap();
        let blocked = run(&[
            "restore",
            "--db",
            db_path.to_str().unwrap(),
            "--backup",
            backup_path.to_str().unwrap(),
        ]);
        assert_eq!(blocked.status.code(), Some(2));
        assert!(
            String::from_utf8_lossy(&blocked.stderr).contains("in use"),
            "stderr: {}",
            String::from_utf8_lossy(&blocked.stderr)
        );
        drop(open);
    }

    // 不正なバックアップは失敗。
    let invalid_backup = dir.path().join("not-a-db.bin");
    std::fs::write(&invalid_backup, b"not a sqlite database").unwrap();
    let invalid = run(&[
        "restore",
        "--db",
        db_path.to_str().unwrap(),
        "--backup",
        invalid_backup.to_str().unwrap(),
    ]);
    assert_eq!(invalid.status.code(), Some(2));

    let missing_backup = run(&[
        "restore",
        "--db",
        db_path.to_str().unwrap(),
        "--backup",
        dir.path().join("missing.db").to_str().unwrap(),
    ]);
    assert_eq!(missing_backup.status.code(), Some(2));
}

#[test]
fn export_json_and_csv() {
    let dir = TempDir::new().unwrap();
    let db_path = seeded_db(&dir);
    let expected_json = Db::open(&db_path).unwrap().export_json().unwrap();
    let expected_csv = Db::open(&db_path)
        .unwrap()
        .export_table_csv("accounts")
        .unwrap();

    let json_output = run(&["export", "--db", db_path.to_str().unwrap(), "--json"]);
    assert!(json_output.status.success());
    assert_eq!(
        String::from_utf8(json_output.stdout).unwrap(),
        expected_json
    );

    let csv_output = run(&[
        "export",
        "--db",
        db_path.to_str().unwrap(),
        "--csv",
        "accounts",
    ]);
    assert!(csv_output.status.success());
    assert_eq!(String::from_utf8(csv_output.stdout).unwrap(), expected_csv);

    let out_json = dir.path().join("out.json");
    let json_file = run(&[
        "export",
        "--db",
        db_path.to_str().unwrap(),
        "--json",
        "--output",
        out_json.to_str().unwrap(),
    ]);
    assert!(json_file.status.success());
    assert_eq!(std::fs::read_to_string(&out_json).unwrap(), expected_json);

    let out_csv = dir.path().join("out.csv");
    let csv_file = run(&[
        "export",
        "--db",
        db_path.to_str().unwrap(),
        "--csv",
        "accounts",
        "--output",
        out_csv.to_str().unwrap(),
    ]);
    assert!(csv_file.status.success());
    assert_eq!(std::fs::read_to_string(&out_csv).unwrap(), expected_csv);

    // 引数・入力エラー。
    for args in [
        vec!["export", "--db", db_path.to_str().unwrap()],
        vec![
            "export",
            "--db",
            db_path.to_str().unwrap(),
            "--json",
            "--csv",
            "accounts",
        ],
        vec![
            "export",
            "--db",
            db_path.to_str().unwrap(),
            "--csv",
            "does_not_exist",
        ],
        vec![
            "export",
            "--db",
            dir.path().join("missing.db").to_str().unwrap(),
            "--json",
        ],
    ] {
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "args: {args:?}");
    }
}

#[test]
fn help_lists_runtime_subcommands() {
    let output = run(&["--help"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    for expected in [
        "choai serve",
        "choai backup",
        "choai restore",
        "choai export",
        "choai verify",
        "choai mcp",
    ] {
        assert!(
            stdout.contains(expected),
            "missing {expected} in:\n{stdout}"
        );
    }
}
