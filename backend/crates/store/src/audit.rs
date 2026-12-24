use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::StoreError;

/// 監査対象の操作。`JSON` / DB では `"update"` / `"delete"`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AuditAction {
    /// 既存の仕訳を訂正した。
    Update,
    /// 仕訳を削除した。
    Delete,
}

impl AuditAction {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Update => "update",
            Self::Delete => "delete",
        }
    }

    fn from_db(value: &str) -> Result<Self, StoreError> {
        match value {
            "update" => Ok(Self::Update),
            "delete" => Ok(Self::Delete),
            other => Err(StoreError::InvalidData(format!(
                "invalid audit action: {other}"
            ))),
        }
    }
}

/// 監査ログに追記する内容。`before` / `after` は `JSON` 値。
#[derive(Debug, Clone, PartialEq)]
pub struct NewAuditEntry {
    /// 操作種別。
    pub action: AuditAction,
    /// 変更前のスナップショット。
    pub before: Value,
    /// 変更後のスナップショット。
    pub after: Value,
    /// 訂正・削除の理由（任意）。
    pub reason: Option<String>,
}

/// 監査ログの 1 行。`before_json` / `after_json` は保存した `JSON` 文字列。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogRow {
    /// 行 id（追記順）。
    pub id: i64,
    /// 対象の仕訳 id。
    pub journal_id: i64,
    /// 操作種別。
    pub action: AuditAction,
    /// 変更前の `JSON` 文字列。
    pub before_json: String,
    /// 変更後の `JSON` 文字列。
    pub after_json: String,
    /// 理由（任意）。
    pub reason: Option<String>,
    /// 追記時刻（UTC、`YYYY-MM-DDTHH:MM:SS.mmmZ`）。
    pub occurred_at: String,
}

/// 監査ログを 1 行追記し、挿入した id を返す。
///
/// トランザクション内から呼ぶ場合は `Connection` を直接渡すこと。
///
/// # Errors
///
/// `JSON` 化に失敗、または DB の制約・実行に失敗した場合。
pub fn append_journal_audit(
    conn: &Connection,
    journal_id: i64,
    entry: &NewAuditEntry,
) -> Result<i64, StoreError> {
    let before_json = serde_json::to_string(&entry.before)
        .map_err(|err| StoreError::InvalidData(err.to_string()))?;
    let after_json = serde_json::to_string(&entry.after)
        .map_err(|err| StoreError::InvalidData(err.to_string()))?;
    conn.execute(
        "INSERT INTO journal_audit_log \
         (journal_id, action, before_json, after_json, reason, occurred_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
        params![
            journal_id,
            entry.action.as_str(),
            before_json,
            after_json,
            entry.reason
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 監査ログを追記順（id 昇順）で返す。
///
/// # Errors
///
/// クエリに失敗、または保存された `action` が不正な場合。
pub(crate) fn journal_audit(
    conn: &Connection,
    journal_id: i64,
) -> Result<Vec<AuditLogRow>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, journal_id, action, before_json, after_json, reason, occurred_at \
         FROM journal_audit_log WHERE journal_id = ?1 ORDER BY id ASC",
    )?;
    let rows = stmt.query_map(params![journal_id], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, String>(6)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (id, journal_id, action, before_json, after_json, reason, occurred_at) = row?;
        result.push(AuditLogRow {
            id,
            journal_id,
            action: AuditAction::from_db(&action)?,
            before_json,
            after_json,
            reason,
            occurred_at,
        });
    }
    Ok(result)
}
