//! `choai` の SQLite 永続化基盤。
//!
//! 接続と PRAGMA、番号付き SQL マイグレーション、監査ログ、
//! バックアップ（`VACUUM INTO`）と復元、JSON / CSV エクスポートを提供する。
//! ドメインの検証・計算は持たない。

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod api_keys;
mod audit;
mod backup;
mod db;
mod error;
mod export;
pub mod fx;
pub mod imports;
pub mod ledger;
mod migrations;
pub mod securities;
pub use api_keys::ApiKeyRecord;
pub use imports::{ImportApplyResult, ImportSourceRecord};

pub use audit::{AuditAction, AuditLogRow, NewAuditEntry, append_journal_audit};
pub use backup::{
    ForeignKeyViolation, IntegrityReport, check_backup, integrity_check, restore_from,
};
pub use db::Db;
pub use error::StoreError;
pub use fx::{ImportMeta, ImportSummary, InsertOutcome};
