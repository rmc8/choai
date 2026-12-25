use std::path::PathBuf;

use thiserror::Error;

/// `choai-store` のエラー。
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum StoreError {
    /// `rusqlite` が返したエラー。
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// 接続のロックが poison されている（過去の操作が panic した）。
    #[error("SQLite connection lock is poisoned")]
    ConnectionPoisoned,
    /// マイグレーションの適用に失敗した。
    #[error("migration failed: {0}")]
    Migration(String),
    /// パスが扱えない（バックアップ先など）。
    #[error("invalid path: {0}")]
    InvalidPath(PathBuf),
    /// バックアップ先に既にファイルがある。
    #[error("backup destination already exists: {0}")]
    BackupDestinationExists(PathBuf),
    /// バックアップとして扱えない（壊れている・SQLite でない等）。
    #[error("invalid backup: {0}")]
    BackupInvalid(String),
    /// データベースが他のプロセスで使用中（復元不可）。
    #[error("database is in use: {0}")]
    DatabaseInUse(PathBuf),
    /// このビルドが知らないスキーマ版のバックアップ。
    #[error("unsupported schema version: {0}")]
    UnsupportedSchemaVersion(u32),
    /// 保存・エクスポートできない値種別（`REAL` / BLOB）。
    #[error("unsupported value type {kind} in {table}.{column}")]
    UnsupportedValue {
        /// テーブル名。
        table: String,
        /// 列名。
        column: String,
        /// 値種別（`REAL` / `BLOB`）。
        kind: String,
    },
    /// テーブルが存在しない、または内部テーブル。
    #[error("unknown table: {0}")]
    UnknownTable(String),
    /// テーブル名として不正。
    #[error("invalid table name: {0}")]
    InvalidTableName(String),
    /// ファイル入出力の失敗。
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// 保存データの内容が不正（`JSON` 変換・UTF-8 等）。
    #[error("invalid data: {0}")]
    InvalidData(String),
    /// `fx` の検証・検索エラー。
    #[error(transparent)]
    Fx(#[from] choai_core::FxError),
    /// 同じキーの為替レートが異なる内容で既に存在する。
    #[error("為替レートが競合しています: {rate_date} ({kind}, {source_id})")]
    RateConflict {
        /// レート適用日（`YYYY-MM-DD`）。
        rate_date: String,
        /// レート種別。
        kind: String,
        /// 出所。
        source_id: String,
    },
    /// `ledger` の検証・ドメインエラー。
    #[error(transparent)]
    Ledger(#[from] choai_core::LedgerError),
    /// 会計年度が見つからない。
    #[error("会計年度が見つかりません: {0}")]
    FiscalYearNotFound(i32),
    /// 会計年度が既に存在する。
    #[error("会計年度は既に存在します: {0}")]
    FiscalYearAlreadyExists(i32),
    /// 会計年度が締め切られている。
    #[error("会計年度は締め切られています: {0}")]
    FiscalYearClosed(i32),
    /// 勘定科目が見つからない。
    #[error("勘定科目が見つかりません: {0}")]
    AccountNotFound(String),
    /// 勘定科目が既に存在する。
    #[error("勘定科目は既に存在します: {0}")]
    AccountAlreadyExists(String),
    /// 勘定科目が参照されている。
    #[error("勘定科目は使用中です: {0}")]
    AccountInUse(String),
    /// 仕訳が見つからない。
    #[error("仕訳が見つかりません: {0}")]
    JournalNotFound(i64),
    /// 同じ `content_hash` の仕訳が既に存在する。
    #[error("同じ content_hash の仕訳が既に存在します: {0}")]
    DuplicateContentHash(String),
    /// 固定資産が見つからない。
    #[error("固定資産が見つかりません: {0}")]
    AssetNotFound(i64),
    /// 固定資産に記帳済み償却費があり、変更できない。
    #[error("固定資産に記帳済みの償却費があります: {0}")]
    AssetPosted(i64),
    /// 固定資産に償却エントリがあり、削除できない。
    #[error("固定資産は使用中です: {0}")]
    AssetInUse(i64),
    /// 記帳済み償却費と再計算結果が競合する。
    #[error("減価償却費が競合しています: asset_id={asset_id}, fiscal_year={fiscal_year}")]
    DepreciationConflict {
        /// 資産 ID。
        asset_id: i64,
        /// 対象年度。
        fiscal_year: i32,
    },
    /// `securities` の検証・ドメインエラー。
    #[error(transparent)]
    Securities(#[from] choai_core::securities::SecuritiesError),
    /// 証券口座が見つからない。
    #[error("証券口座が見つかりません: {0}")]
    SecuritiesAccountNotFound(i64),
    /// 証券口座が既に存在する。
    #[error("証券口座は既に存在します: {0}")]
    SecuritiesAccountAlreadyExists(String),
    /// 証券口座が参照されている。
    #[error("証券口座は使用中です: {0}")]
    SecuritiesAccountInUse(i64),
    /// 銘柄が見つからない。
    #[error("銘柄が見つかりません: {0}")]
    SecuritiesInstrumentNotFound(i64),
    /// 銘柄が既に存在する。
    #[error("銘柄は既に存在します: {0}")]
    SecuritiesInstrumentAlreadyExists(String),
    /// 銘柄が参照されている。
    #[error("銘柄は使用中です: {0}")]
    SecuritiesInstrumentInUse(i64),
    /// 証券取引が見つからない。
    #[error("証券取引が見つかりません: {0}")]
    SecuritiesTransactionNotFound(i64),
    /// 証券収益が見つからない。
    #[error("証券収益が見つかりません: {0}")]
    SecuritiesIncomeNotFound(i64),
    /// RSU 受給が見つからない。
    #[error("RSU 受給が見つかりません: {0}")]
    SecuritiesRsuVestNotFound(i64),
    /// 繰越損失の残高が見つからない。
    #[error("繰越損失の残高が見つかりません: {0}")]
    SecuritiesCarryoverNotFound(i32),
    /// `tax` の検証・ドメインエラー。
    #[error(transparent)]
    Tax(#[from] choai_core::tax::TaxError),
    /// 外国税額控除の繰越残高が見つからない。
    #[error("外国税額控除の繰越残高が見つかりません: {0}")]
    ForeignTaxCarryoverNotFound(i32),
    /// 同じファイル（`SHA-256`）が既に取り込まれている。
    #[error("このファイルは既に取り込まれています: {0}")]
    ImportAlreadyImported(String),
    /// 不正な行が 1 行以上あり、取込を拒否した。
    #[error("取り込めない行が {} 行あります", .0.len())]
    ImportHasInvalidRows(Vec<choai_core::ImportRowError>),
    /// `imports` の検証・解析エラー。
    #[error(transparent)]
    Imports(#[from] choai_core::ImportsError),
}
