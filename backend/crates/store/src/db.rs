use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, Transaction};

use crate::audit::{self, AuditLogRow, NewAuditEntry};
use crate::backup;
use crate::error::StoreError;
use crate::export;
use crate::fx::{ImportMeta, ImportSummary};
use crate::migrations;

#[derive(Clone, Copy)]
enum Storage {
    File,
    Memory,
}

/// 開いた `SQLite` 接続。1 プロセス 1 接続を `Mutex` で共有する。
///
/// 複数プロセスは `SQLite` のロックと `busy_timeout` で調停する。
#[derive(Debug)]
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// ファイル DB を開き、PRAGMA を設定し、マイグレーションを適用する。
    ///
    /// 親ディレクトリは事前に存在していること（作成は runtime の責務）。
    ///
    /// # Errors
    ///
    /// ファイルを開けない、`SQLite` の設定・マイグレーションに失敗した場合。
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let conn = Connection::open(path)?;
        Self::from_connection(conn, Storage::File)
    }

    /// インメモリ DB を開き、PRAGMA とマイグレーションを適用する（テスト用）。
    ///
    /// # Errors
    ///
    /// `SQLite` の設定・マイグレーションに失敗した場合。
    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn, Storage::Memory)
    }

    fn from_connection(mut conn: Connection, storage: Storage) -> Result<Self, StoreError> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")?;
        if matches!(storage, Storage::File) {
            conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        }
        migrations::run(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 現在のスキーマ版（`PRAGMA user_version`）を返す。
    ///
    /// # Errors
    ///
    /// クエリに失敗した、または版が `u32` に収まらない場合。
    pub fn schema_version(&self) -> Result<u32, StoreError> {
        self.with_conn(|conn| {
            let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
            u32::try_from(version)
                .map_err(|_| StoreError::Migration(format!("invalid schema version: {version}")))
        })
    }

    /// 接続を借用して処理を実行する。
    ///
    /// トランザクション内から `Db` のメソッドを呼ばないこと（`Mutex` の自己デッドロック）。
    ///
    /// # Errors
    ///
    /// `f` が返したエラー、または `SQLite` のエラー。
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let guard = self.lock();
        f(&guard)
    }

    /// トランザクションを開始し、`Ok` でコミット、`Err` でロールバックする。
    ///
    /// # Errors
    ///
    /// `f` が返したエラー、または `SQLite` のエラー。
    pub fn with_tx<T>(
        &self,
        f: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut guard = self.lock();
        let tx = guard.transaction()?;
        let value = f(&tx)?;
        tx.commit()?;
        Ok(value)
    }

    /// `VACUUM INTO` で一貫したバックアップを作る。`dest` は存在してはならない。
    ///
    /// # Errors
    ///
    /// バックアップ先が既存、パスが扱えない、または `SQLite` のバックアップに失敗した場合。
    pub fn backup_to(&self, dest: &Path) -> Result<(), StoreError> {
        let guard = self.lock();
        backup::backup_to(&guard, dest)
    }

    /// 監査ログを 1 行追記し、挿入した id を返す。
    ///
    /// # Errors
    ///
    /// 保存に失敗した場合（制約違反・DB エラー）。
    pub fn append_journal_audit(
        &self,
        journal_id: i64,
        entry: &NewAuditEntry,
    ) -> Result<i64, StoreError> {
        self.with_conn(|conn| audit::append_journal_audit(conn, journal_id, entry))
    }

    /// 監査ログを追記順（id 昇順）で返す。
    ///
    /// # Errors
    ///
    /// クエリに失敗、または保存された `action` が不正な場合。
    pub fn journal_audit(&self, journal_id: i64) -> Result<Vec<AuditLogRow>, StoreError> {
        self.with_conn(|conn| audit::journal_audit(conn, journal_id))
    }

    /// 全テーブルの `JSON` エクスポートを返す。
    ///
    /// # Errors
    ///
    /// クエリに失敗、`REAL` / BLOB が混入した、または `JSON` 化に失敗した場合。
    pub fn export_json(&self) -> Result<String, StoreError> {
        self.with_conn(export::export_json)
    }

    /// 1 テーブルの `CSV` エクスポートを返す。
    ///
    /// # Errors
    ///
    /// テーブルが存在しない・不正、クエリに失敗、`REAL` / BLOB が混入した場合。
    pub fn export_table_csv(&self, table: &str) -> Result<String, StoreError> {
        self.with_conn(|conn| export::export_table_csv(conn, table))
    }

    /// 正規化 `CSV` を為替レートとして取り込む（全行成功か全ロールバック）。
    ///
    /// # Errors
    ///
    /// `CSV` の解析・検証エラー、既存レートとの衝突、または `SQLite` のエラー。
    pub fn import_fx_rates_csv(
        &self,
        csv: &str,
        meta: &ImportMeta,
    ) -> Result<ImportSummary, StoreError> {
        let mut guard = self.lock();
        crate::fx::import_rates_csv(&mut guard, csv, meta)
    }
}
