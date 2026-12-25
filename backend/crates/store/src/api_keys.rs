//! API キーの保存と検索（`api_keys`）。
//!
//! 平文キーは保存せず、呼び出し側で計算した `SHA-256`（小文字 hex）だけを持つ。

use rusqlite::{Connection, OptionalExtension, params};

use crate::error::StoreError;

const COLUMNS: &str = "id, name, key_prefix, key_hash, last_used_at, revoked_at, created_at";

/// API キー 1 行（ハッシュを含む）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiKeyRecord {
    /// キー ID。
    pub id: i64,
    /// 表示名。
    pub name: String,
    /// 表示用の先頭文字列（秘密ではない）。
    pub key_prefix: String,
    /// 平文キーの `SHA-256`（小文字 hex）。
    pub key_hash: String,
    /// 最後に認証で使われた日時（UTC、ISO 8601）。
    pub last_used_at: Option<String>,
    /// 失効日時（UTC、ISO 8601）。`None` は有効。
    pub revoked_at: Option<String>,
    /// 作成日時（UTC、ISO 8601）。
    pub created_at: String,
}

fn map_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<ApiKeyRecord> {
    Ok(ApiKeyRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        key_prefix: row.get(2)?,
        key_hash: row.get(3)?,
        last_used_at: row.get(4)?,
        revoked_at: row.get(5)?,
        created_at: row.get(6)?,
    })
}

pub(crate) fn create_api_key(
    conn: &Connection,
    name: &str,
    key_prefix: &str,
    key_hash: &str,
) -> Result<ApiKeyRecord, StoreError> {
    conn.execute(
        "INSERT INTO api_keys (name, key_prefix, key_hash) VALUES (?1, ?2, ?3)",
        params![name, key_prefix, key_hash],
    )?;
    let id = conn.last_insert_rowid();
    get_api_key(conn, id)?.ok_or_else(|| StoreError::InvalidData("api key not found".to_owned()))
}

pub(crate) fn get_api_key(conn: &Connection, id: i64) -> Result<Option<ApiKeyRecord>, StoreError> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM api_keys WHERE id = ?1"),
        [id],
        map_record,
    )
    .optional()
    .map_err(StoreError::from)
}

pub(crate) fn list_api_keys(conn: &Connection) -> Result<Vec<ApiKeyRecord>, StoreError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM api_keys ORDER BY created_at DESC, id DESC"
    ))?;
    let rows = stmt.query_map([], map_record)?;
    let mut keys = Vec::new();
    for row in rows {
        keys.push(row?);
    }
    Ok(keys)
}

/// 失効していないキーをハッシュで引く。
pub(crate) fn find_active_api_key(
    conn: &Connection,
    key_hash: &str,
) -> Result<Option<ApiKeyRecord>, StoreError> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM api_keys WHERE key_hash = ?1 AND revoked_at IS NULL"),
        [key_hash],
        map_record,
    )
    .optional()
    .map_err(StoreError::from)
}

/// 認証で使われた日時を更新する。
pub(crate) fn touch_api_key_used(conn: &Connection, id: i64) -> Result<(), StoreError> {
    conn.execute(
        "UPDATE api_keys
            SET last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?1",
        [id],
    )?;
    Ok(())
}

/// キーを失効させる。存在すれば `true`、無ければ `false`。失効済みなら何もしない。
pub(crate) fn revoke_api_key(conn: &Connection, id: i64) -> Result<bool, StoreError> {
    let updated = conn.execute(
        "UPDATE api_keys
            SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
          WHERE id = ?1 AND revoked_at IS NULL",
        [id],
    )?;
    if updated > 0 {
        return Ok(true);
    }
    Ok(get_api_key(conn, id)?.is_some())
}
