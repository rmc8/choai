use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::error::StoreError;

/// 埋め込みマイグレーション一式。forward-only（down を持たない）。
const MIGRATIONS: &[M<'static>] = &[
    M::up(include_str!("../migrations/0001_journal_audit_log.sql")),
    M::up(include_str!("../migrations/0002_fx_rates.sql")),
    M::up(include_str!("../migrations/0003_ledger.sql")),
    M::up(include_str!("../migrations/0004_assets.sql")),
    M::up(include_str!("../migrations/0005_securities.sql")),
    M::up(include_str!("../migrations/0006_securities_disposal.sql")),
    M::up(include_str!(
        "../migrations/0007_securities_loss_carryover.sql"
    )),
    M::up(include_str!("../migrations/0008_securities_income_tax.sql")),
    M::up(include_str!("../migrations/0009_import_sources.sql")),
    M::up(include_str!("../migrations/0010_api_keys.sql")),
];

fn migrations() -> Migrations<'static> {
    Migrations::new(MIGRATIONS.to_vec())
}

/// このビルドが知っている最大のスキーマ版（`PRAGMA user_version` の上限）。
pub(crate) fn latest_version() -> u32 {
    u32::try_from(MIGRATIONS.len()).unwrap_or(u32::MAX)
}

/// 未適用のマイグレーションを順に適用する。
pub(crate) fn run(conn: &mut Connection) -> Result<(), StoreError> {
    migrations()
        .to_latest(conn)
        .map_err(|err| StoreError::Migration(err.to_string()))
}
