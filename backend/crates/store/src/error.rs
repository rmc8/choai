use std::path::PathBuf;

use thiserror::Error;

/// `choai-store` のエラー。
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum StoreError {
    /// `rusqlite` が返したエラー。
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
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
}
