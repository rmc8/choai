//! `choai-store` の統合テスト（一時ファイル / インメモリ DB）。

#![allow(clippy::panic_in_result_fn, reason = "テストでは assert で失敗を表す")]

use std::fs;
use std::path::{Path, PathBuf};

use choai_store::{
    AuditAction, Db, NewAuditEntry, StoreError, append_journal_audit, check_backup,
    integrity_check, restore_from,
};
use rusqlite::{Connection, params};
use serde_json::json;
use tempfile::TempDir;

fn temp_db() -> Result<(TempDir, PathBuf), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let path = dir.path().join("choai.db");
    Ok((dir, path))
}

fn update_entry() -> NewAuditEntry {
    NewAuditEntry {
        action: AuditAction::Update,
        before: json!({"amount": 1000}),
        after: json!({"amount": 1200}),
        reason: Some("金額の訂正".to_owned()),
    }
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut raw = path.as_os_str().to_os_string();
    raw.push(suffix);
    PathBuf::from(raw)
}

#[test]
fn open_sets_pragmas_and_migrates() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    let db = Db::open(&path)?;
    db.with_conn(|conn| {
        let foreign_keys: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
        assert_eq!(foreign_keys, 1);
        let timeout: i64 = conn.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
        assert_eq!(timeout, 5000);
        let mode: String = conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        assert_eq!(mode, "wal");
        Ok(())
    })?;
    assert_eq!(db.schema_version()?, 10);
    drop(db);

    let reopened = Db::open(&path)?;
    assert_eq!(reopened.schema_version()?, 10);
    Ok(())
}

#[test]
fn in_memory_sets_pragmas_and_migrates() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.with_conn(|conn| {
        let foreign_keys: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
        assert_eq!(foreign_keys, 1);
        let timeout: i64 = conn.query_row("PRAGMA busy_timeout", [], |row| row.get(0))?;
        assert_eq!(timeout, 5000);
        Ok(())
    })?;
    assert_eq!(db.schema_version()?, 10);
    Ok(())
}

#[test]
fn empty_file_is_migrated() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    fs::File::create(&path)?;
    let db = Db::open(&path)?;
    assert_eq!(db.schema_version()?, 10);
    Ok(())
}

#[test]
fn with_tx_rolls_back_on_error_and_commits_on_ok() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let entry = update_entry();
    let failed: Result<i64, StoreError> = db.with_tx(|tx| {
        append_journal_audit(tx, 7, &entry)?;
        Err(StoreError::InvalidData("rollback".to_owned()))
    });
    assert!(failed.is_err());
    assert_eq!(db.journal_audit(7)?.len(), 0);

    let id = db.with_tx(|tx| append_journal_audit(tx, 7, &entry))?;
    assert!(id > 0);
    assert_eq!(db.journal_audit(7)?.len(), 1);
    Ok(())
}

#[test]
fn audit_append_and_read() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let first_id = db.append_journal_audit(10, &update_entry())?;
    let delete_entry = NewAuditEntry {
        action: AuditAction::Delete,
        before: json!({"id": 5, "memo": "不要"}),
        after: json!(null),
        reason: None,
    };
    let second_id = db.append_journal_audit(10, &delete_entry)?;
    assert!(second_id > first_id);

    let rows = db.journal_audit(10)?;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, first_id);
    assert_eq!(rows[0].action, AuditAction::Update);
    assert_eq!(rows[0].reason.as_deref(), Some("金額の訂正"));
    let before: serde_json::Value = serde_json::from_str(&rows[0].before_json)?;
    assert_eq!(before, json!({"amount": 1000}));
    let after: serde_json::Value = serde_json::from_str(&rows[0].after_json)?;
    assert_eq!(after, json!({"amount": 1200}));
    assert_eq!(rows[0].occurred_at.len(), 24);
    assert!(rows[0].occurred_at.ends_with('Z'));
    assert_eq!(rows[0].occurred_at.as_bytes()[10], b'T');

    assert_eq!(rows[1].action, AuditAction::Delete);
    assert_eq!(rows[1].reason, None);
    assert_eq!(rows[1].after_json, "null");
    assert_eq!(db.journal_audit(999)?.len(), 0);
    Ok(())
}

#[test]
fn audit_rows_cannot_be_updated_or_deleted() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.append_journal_audit(10, &update_entry())?;

    let update = db.with_conn(|conn| {
        let changed = conn.execute("UPDATE journal_audit_log SET reason = 'x'", [])?;
        Ok(changed)
    });
    let error = update.expect_err("update must be rejected");
    assert!(error.to_string().contains("append-only"));

    let delete = db.with_conn(|conn| {
        let changed = conn.execute("DELETE FROM journal_audit_log", [])?;
        Ok(changed)
    });
    let error = delete.expect_err("delete must be rejected");
    assert!(error.to_string().contains("append-only"));
    Ok(())
}

#[test]
fn audit_constraints_reject_invalid_rows() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let invalid_action = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO journal_audit_log \
             (journal_id, action, before_json, after_json, occurred_at) \
             VALUES (1, 'create', '{}', '{}', '2026-01-01T00:00:00.000Z')",
            [],
        )?;
        Ok(())
    });
    assert!(invalid_action.is_err());

    let invalid_json = db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO journal_audit_log \
             (journal_id, action, before_json, after_json, occurred_at) \
             VALUES (1, 'update', 'not json', '{}', '2026-01-01T00:00:00.000Z')",
            [],
        )?;
        Ok(())
    });
    assert!(invalid_json.is_err());
    Ok(())
}

#[test]
fn backup_and_restore_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let (dir, db_path) = temp_db()?;
    let db = Db::open(&db_path)?;
    db.append_journal_audit(10, &update_entry())?;

    let backup_path = dir.path().join("backup.db");
    db.backup_to(&backup_path)?;
    assert_eq!(check_backup(&backup_path)?, 10);

    let backed_up = Db::open(&backup_path)?;
    assert_eq!(backed_up.journal_audit(10)?.len(), 1);
    drop(backed_up);

    db.append_journal_audit(10, &update_entry())?;
    assert_eq!(db.journal_audit(10)?.len(), 2);
    drop(db);

    fs::write(sidecar(&db_path, "-wal"), b"stale")?;
    fs::write(sidecar(&db_path, "-shm"), b"stale")?;
    restore_from(&backup_path, &db_path)?;
    assert!(!sidecar(&db_path, "-wal").exists());
    assert!(!sidecar(&db_path, "-shm").exists());

    let restored = Db::open(&db_path)?;
    assert_eq!(restored.journal_audit(10)?.len(), 1);
    Ok(())
}

#[test]
fn backup_refuses_existing_destination() -> Result<(), Box<dyn std::error::Error>> {
    let (dir, db_path) = temp_db()?;
    let db = Db::open(&db_path)?;
    let dest = dir.path().join("existing.db");
    fs::write(&dest, b"")?;
    let error = db
        .backup_to(&dest)
        .expect_err("existing destination must fail");
    assert!(matches!(error, StoreError::BackupDestinationExists(_)));
    Ok(())
}

#[test]
fn check_backup_rejects_invalid_files() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let garbage = dir.path().join("garbage.db");
    fs::write(&garbage, b"definitely not sqlite")?;
    let error = check_backup(&garbage).expect_err("garbage must be rejected");
    assert!(matches!(error, StoreError::BackupInvalid(_)));

    let empty = dir.path().join("empty.db");
    fs::File::create(&empty)?;
    let error = check_backup(&empty).expect_err("empty database must be rejected");
    assert!(matches!(error, StoreError::BackupInvalid(_)));

    let future = dir.path().join("future.db");
    {
        let conn = Connection::open(&future)?;
        conn.execute_batch("PRAGMA user_version = 99;")?;
    }
    let error = check_backup(&future).expect_err("future version must be rejected");
    assert!(matches!(error, StoreError::UnsupportedSchemaVersion(99)));
    Ok(())
}

#[test]
fn restore_rejects_open_database_and_keeps_it_intact() -> Result<(), Box<dyn std::error::Error>> {
    let (dir, db_path) = temp_db()?;
    let backup_path = dir.path().join("backup.db");
    {
        let db = Db::open(&db_path)?;
        db.append_journal_audit(10, &update_entry())?;
        db.backup_to(&backup_path)?;
    }
    let open = Db::open(&db_path)?;
    open.append_journal_audit(10, &update_entry())?;
    let error = restore_from(&backup_path, &db_path).expect_err("open database must be rejected");
    assert!(matches!(error, StoreError::DatabaseInUse(_)));
    assert_eq!(open.journal_audit(10)?.len(), 2);
    drop(open);

    restore_from(&backup_path, &db_path)?;
    let restored = Db::open(&db_path)?;
    assert_eq!(restored.journal_audit(10)?.len(), 1);
    let leftovers: Vec<String> = fs::read_dir(dir.path())?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.contains(".restore."))
        .collect();
    assert!(leftovers.is_empty(), "temporary files left: {leftovers:?}");
    Ok(())
}

#[test]
fn restore_rejects_corrupt_and_same_path() -> Result<(), Box<dyn std::error::Error>> {
    let (dir, db_path) = temp_db()?;
    let db = Db::open(&db_path)?;
    let backup_path = dir.path().join("backup.db");
    db.backup_to(&backup_path)?;
    drop(db);

    let garbage = dir.path().join("garbage.db");
    fs::write(&garbage, b"garbage")?;
    let error = restore_from(&garbage, &db_path).expect_err("corrupt backup must be rejected");
    assert!(matches!(error, StoreError::BackupInvalid(_)));

    let error = restore_from(&backup_path, &backup_path).expect_err("same path must be rejected");
    assert!(matches!(error, StoreError::BackupInvalid(_)));
    Ok(())
}

#[test]
fn integrity_check_reports_ok() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.append_journal_audit(10, &update_entry())?;
    let report = db.with_conn(integrity_check)?;
    assert!(report.is_ok());
    assert_eq!(report.integrity, vec!["ok".to_owned()]);
    assert_eq!(report.foreign_keys.len(), 0);
    Ok(())
}

#[test]
fn export_json_preserves_column_and_table_order() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.append_journal_audit(10, &update_entry())?;
    db.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TABLE zeta (b INTEGER, a TEXT); \
             INSERT INTO zeta (b, a) VALUES (1, 'x'); \
             CREATE TABLE alpha (n INTEGER);",
        )?;
        Ok(())
    })?;

    let raw = db.export_json()?;
    let value: serde_json::Value = serde_json::from_str(&raw)?;
    assert_eq!(value["schema_version"], json!(10));
    let tables = value["tables"].as_object().expect("tables object");
    assert!(tables.contains_key("journal_audit_log"));
    assert!(tables.contains_key("zeta"));
    assert!(tables.contains_key("alpha"));
    assert!(!tables.contains_key("sqlite_sequence"));
    assert_eq!(value["tables"]["zeta"][0]["a"], json!("x"));
    assert_eq!(value["tables"]["zeta"][0]["b"], json!(1));
    assert_eq!(value["tables"]["alpha"], json!([]));

    let b_pos = raw.find("\"b\":1").expect("b cell");
    let a_pos = raw.find("\"a\":\"x\"").expect("a cell");
    assert!(b_pos < a_pos);
    let alpha_pos = raw.find("\"alpha\":[").expect("alpha table");
    let zeta_pos = raw.find("\"zeta\":[").expect("zeta table");
    assert!(alpha_pos < zeta_pos);
    Ok(())
}

#[test]
fn export_json_rejects_real_and_blob() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TABLE bad_real (x REAL); \
             INSERT INTO bad_real (x) VALUES (1.5);",
        )?;
        Ok(())
    })?;
    let error = db.export_json().expect_err("REAL must fail");
    assert!(
        matches!(error, StoreError::UnsupportedValue { ref kind, .. } if kind == "REAL"),
        "unexpected error: {error}"
    );

    let db = Db::open_in_memory()?;
    db.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TABLE bad_blob (x BLOB); \
             INSERT INTO bad_blob (x) VALUES (X'00');",
        )?;
        Ok(())
    })?;
    let error = db.export_json().expect_err("BLOB must fail");
    assert!(
        matches!(error, StoreError::UnsupportedValue { ref kind, .. } if kind == "BLOB"),
        "unexpected error: {error}"
    );
    Ok(())
}

#[test]
fn export_csv_quotes_and_nulls() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.with_conn(|conn| {
        conn.execute_batch("CREATE TABLE csvtest (name TEXT, note TEXT, amount INTEGER);")?;
        conn.execute(
            "INSERT INTO csvtest (name, note, amount) VALUES (?1, ?2, ?3)",
            params!["a,b", "say \"hi\"\nnext", 100],
        )?;
        conn.execute(
            "INSERT INTO csvtest (name, note, amount) VALUES (NULL, ?1, NULL)",
            params!["plain"],
        )?;
        Ok(())
    })?;
    let csv = db.export_table_csv("csvtest")?;
    assert_eq!(
        csv,
        "name,note,amount\n\"a,b\",\"say \"\"hi\"\"\nnext\",100\n,plain,\n"
    );
    Ok(())
}

#[test]
fn export_csv_rejects_unknown_and_invalid_tables() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    db.append_journal_audit(10, &update_entry())?;

    let error = db
        .export_table_csv("no_such_table")
        .expect_err("missing table must fail");
    assert!(matches!(error, StoreError::UnknownTable(_)));

    let error = db
        .export_table_csv("sqlite_sequence")
        .expect_err("internal table must fail");
    assert!(matches!(error, StoreError::UnknownTable(_)));

    let error = db.export_table_csv("").expect_err("empty name must fail");
    assert!(matches!(error, StoreError::InvalidTableName(_)));

    db.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TABLE bad_real (x REAL); \
             INSERT INTO bad_real (x) VALUES (2.5);",
        )?;
        Ok(())
    })?;
    let error = db.export_table_csv("bad_real").expect_err("REAL must fail");
    assert!(
        matches!(error, StoreError::UnsupportedValue { ref kind, .. } if kind == "REAL"),
        "unexpected error: {error}"
    );
    Ok(())
}

#[test]
fn poisoned_connection_lock_returns_error() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: Result<(), StoreError> = db.with_conn(|_| panic!("boom"));
    }));
    assert!(panicked.is_err(), "closure must panic");
    let error = db
        .with_conn(|_| Ok(()))
        .expect_err("poisoned lock must fail");
    assert!(matches!(error, StoreError::ConnectionPoisoned), "{error}");
    Ok(())
}

#[test]
fn db_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<Db>();
}
