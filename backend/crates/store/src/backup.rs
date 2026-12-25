use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::error::StoreError;
use crate::migrations;

/// `PRAGMA integrity_check` と `PRAGMA foreign_key_check` の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntegrityReport {
    /// `integrity_check` の結果行。正常時は `["ok"]`。
    pub integrity: Vec<String>,
    /// `foreign_key_check` の違反（正常時は空）。
    pub foreign_keys: Vec<ForeignKeyViolation>,
}

impl IntegrityReport {
    /// 整合している（`integrity_check` が `ok` で外部キー違反なし）か。
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.integrity.len() == 1
            && self.integrity.first().is_some_and(|s| s == "ok")
            && self.foreign_keys.is_empty()
    }
}

/// `PRAGMA foreign_key_check` の 1 行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignKeyViolation {
    /// 違反のあるテーブル。
    pub table: String,
    /// 違反のある行の rowid（`WITHOUT ROWID` では `None`）。
    pub rowid: Option<i64>,
    /// 参照先テーブル。
    pub parent: String,
    /// 外部キー番号。
    pub fk_id: i64,
}

/// ファイル DB を `VACUUM INTO` でバックアップする。`dest` は存在してはならない。
///
/// トランザクション内では実行しないこと（`SQLite` の制約）。
///
/// # Errors
///
/// バックアップ先が既存、パスが扱えない、または `SQLite` のバックアップに失敗した場合。
pub(crate) fn backup_to(conn: &Connection, dest: &Path) -> Result<(), StoreError> {
    if dest.exists() {
        return Err(StoreError::BackupDestinationExists(dest.to_path_buf()));
    }
    let dest_str = dest
        .to_str()
        .ok_or_else(|| StoreError::InvalidPath(dest.to_path_buf()))?;
    conn.execute("VACUUM INTO ?1", [dest_str])?;
    Ok(())
}

/// バックアップの健全性を確認し、スキーマ版を返す。
///
/// # Errors
///
/// ファイルが読めない・`SQLite` でない・整合しない（`BackupInvalid`）、
/// またはスキーマ版がこのビルドより新しい（`UnsupportedSchemaVersion`）場合。
pub fn check_backup(path: &Path) -> Result<u32, StoreError> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|err| StoreError::BackupInvalid(err.to_string()))?;
    let report =
        integrity_check(&conn).map_err(|err| StoreError::BackupInvalid(err.to_string()))?;
    if !report.is_ok() {
        return Err(StoreError::BackupInvalid(format!(
            "integrity check failed: {:?}",
            report.integrity
        )));
    }
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|err| StoreError::BackupInvalid(err.to_string()))?;
    let version = u32::try_from(version)
        .map_err(|_| StoreError::BackupInvalid(format!("invalid schema version: {version}")))?;
    if version > migrations::latest_version() {
        return Err(StoreError::UnsupportedSchemaVersion(version));
    }
    if version == 0 {
        return Err(StoreError::BackupInvalid(
            "schema version 0 (uninitialized database)".to_owned(),
        ));
    }
    Ok(version)
}

/// バックアップを検証し、`db` の内容を置き換える。
///
/// `db` を開いている [`crate::Db`] があれば排他ロックの取得に失敗して
/// [`StoreError::DatabaseInUse`] を返す。置き換えは同一ディレクトリの一時ファイルへ
/// コピー・fsync してから rename するため、途中で失敗しても既存の `db` は壊れない。
///
/// # Errors
///
/// バックアップが不正、`backup` と `db` が同一、`db` が使用中、またはファイル操作に
/// 失敗した場合。
pub fn restore_from(backup: &Path, db: &Path) -> Result<(), StoreError> {
    check_backup(backup)?;
    if paths_equal(backup, db) {
        return Err(StoreError::BackupInvalid(
            "backup and database path are the same".to_owned(),
        ));
    }
    let _lock = lock_exclusive(db)?;
    let temp = restore_temp_path(db);
    let replaced = copy_to_temp_and_replace(backup, db, &temp);
    if replaced.is_err() {
        let _ = fs::remove_file(&temp);
    }
    replaced?;
    remove_sidecar(db, "-wal")?;
    remove_sidecar(db, "-shm")?;
    Ok(())
}

/// `db` の隣に置く一時ファイルのパス（プロセスごとに一意）。
fn restore_temp_path(db: &Path) -> PathBuf {
    let mut raw = db.as_os_str().to_os_string();
    raw.push(format!(".restore.{}.tmp", std::process::id()));
    PathBuf::from(raw)
}

fn copy_to_temp_and_replace(backup: &Path, db: &Path, temp: &Path) -> Result<(), StoreError> {
    fs::copy(backup, temp)?;
    fs::File::open(temp)?.sync_all()?;
    replace_file(temp, db)
}

#[cfg(not(windows))]
fn replace_file(temp: &Path, db: &Path) -> Result<(), StoreError> {
    fs::rename(temp, db)?;
    Ok(())
}

#[cfg(windows)]
fn replace_file(temp: &Path, db: &Path) -> Result<(), StoreError> {
    // Windows の rename は既存ファイルを置き換えない。
    if db.exists() {
        fs::remove_file(db)?;
    }
    fs::rename(temp, db)?;
    Ok(())
}

/// `db` に対する実行中ハンドルの有無を示すロックファイルのパス。
fn lock_path(db: &Path) -> PathBuf {
    let mut raw = db.as_os_str().to_os_string();
    raw.push(".lock");
    PathBuf::from(raw)
}

/// `db` のロックファイルを共有ロックで開く（[`crate::Db::open`] が保持する）。
///
/// ロックファイルを作れない場所（読み取り専用の媒体など）では `None` を返し、
/// 監視なしで続行する。排他ロック中のとき（復元処理中）は
/// [`StoreError::DatabaseInUse`] を返す。
///
/// # Errors
///
/// 排他ロックと競合したとき、またはロックファイルの入出力に失敗したとき。
pub(crate) fn lock_shared(db: &Path) -> Result<Option<fs::File>, StoreError> {
    let Ok(file) = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path(db))
    else {
        return Ok(None);
    };
    match file.try_lock_shared() {
        Ok(()) => Ok(Some(file)),
        Err(err) => {
            let err = std::io::Error::from(err);
            if err.kind() == std::io::ErrorKind::WouldBlock {
                Err(StoreError::DatabaseInUse(db.to_path_buf()))
            } else {
                Ok(None)
            }
        }
    }
}

/// 復元中、他の [`crate::Db`] が開いていないことを排他ロックで確かめる。
fn lock_exclusive(db: &Path) -> Result<fs::File, StoreError> {
    let file = fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(lock_path(db))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(err) => {
            let err = std::io::Error::from(err);
            if err.kind() == std::io::ErrorKind::WouldBlock {
                Err(StoreError::DatabaseInUse(db.to_path_buf()))
            } else {
                Err(StoreError::Io(err))
            }
        }
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(canonical_a), Ok(canonical_b)) => canonical_a == canonical_b,
        _ => a == b,
    }
}

fn remove_sidecar(path: &Path, suffix: &str) -> Result<(), StoreError> {
    let mut raw = path.as_os_str().to_os_string();
    raw.push(suffix);
    let sidecar = PathBuf::from(raw);
    match fs::remove_file(sidecar) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(StoreError::Io(err)),
    }
}

/// `PRAGMA integrity_check` と `PRAGMA foreign_key_check` を実行する。
///
/// # Errors
///
/// クエリに失敗した場合。
pub fn integrity_check(conn: &Connection) -> Result<IntegrityReport, StoreError> {
    let mut stmt = conn.prepare("PRAGMA integrity_check")?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut integrity = Vec::new();
    for row in rows {
        integrity.push(row?);
    }

    let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
    let rows = stmt.query_map([], |row| {
        Ok(ForeignKeyViolation {
            table: row.get(0)?,
            rowid: row.get(1)?,
            parent: row.get(2)?,
            fk_id: row.get(3)?,
        })
    })?;
    let mut foreign_keys = Vec::new();
    for row in rows {
        foreign_keys.push(row?);
    }

    Ok(IntegrityReport {
        integrity,
        foreign_keys,
    })
}
