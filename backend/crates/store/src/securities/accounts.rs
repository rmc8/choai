use rusqlite::{Connection, OptionalExtension, params};

use choai_core::securities::{NewSecuritiesAccount, SecuritiesAccount, validate_account};

use super::{ACCOUNT_SELECT, parse_account_kind};
use crate::error::StoreError;

fn account_row(row: &rusqlite::Row<'_>) -> Result<(i64, String, String, String), rusqlite::Error> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
}
fn build_account(
    id: i64,
    name: String,
    broker: String,
    kind: &str,
) -> Result<SecuritiesAccount, StoreError> {
    Ok(SecuritiesAccount {
        id,
        name,
        broker,
        kind: parse_account_kind(kind)?,
    })
}

/// 口座を登録する。
///
/// # Errors
///
/// 入力検証失敗、`(broker, name)` の重複（[`StoreError::SecuritiesAccountAlreadyExists`]）、
/// `SQLite` エラー。
pub fn insert_account(
    conn: &Connection,
    input: &NewSecuritiesAccount,
) -> Result<SecuritiesAccount, StoreError> {
    validate_account(input)?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM securities_accounts WHERE broker = ?1 AND name = ?2)",
        params![input.broker, input.name],
        |row| row.get(0),
    )?;
    if exists {
        return Err(StoreError::SecuritiesAccountAlreadyExists(format!(
            "{} / {}",
            input.broker, input.name
        )));
    }
    conn.execute(
        "INSERT INTO securities_accounts (name, broker, kind) VALUES (?1, ?2, ?3)",
        params![input.name, input.broker, input.kind.as_str()],
    )?;
    let id = conn.last_insert_rowid();
    Ok(SecuritiesAccount {
        id,
        name: input.name.clone(),
        broker: input.broker.clone(),
        kind: input.kind,
    })
}

/// 口座を削除する。取引・収益・RSU から参照されていれば拒否する。
///
/// # Errors
///
/// 口座が無い（[`StoreError::SecuritiesAccountNotFound`]）、参照中
/// （[`StoreError::SecuritiesAccountInUse`]）、`SQLite` エラー。
pub fn delete_account(conn: &Connection, id: i64) -> Result<(), StoreError> {
    if get_account(conn, id)?.is_none() {
        return Err(StoreError::SecuritiesAccountNotFound(id));
    }
    let in_use: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM securities_transactions WHERE account_id = ?1)
             OR EXISTS(SELECT 1 FROM securities_income WHERE account_id = ?1)
             OR EXISTS(SELECT 1 FROM rsu_vests WHERE account_id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if in_use {
        return Err(StoreError::SecuritiesAccountInUse(id));
    }
    conn.execute("DELETE FROM securities_accounts WHERE id = ?1", [id])?;
    Ok(())
}

/// 口座を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_account(conn: &Connection, id: i64) -> Result<Option<SecuritiesAccount>, StoreError> {
    let row = conn
        .query_row(
            &format!("{ACCOUNT_SELECT} WHERE id = ?1"),
            [id],
            account_row,
        )
        .optional()?;
    row.map(|(id, name, broker, kind)| build_account(id, name, broker, &kind))
        .transpose()
}

/// 口座の一覧を ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_accounts(conn: &Connection) -> Result<Vec<SecuritiesAccount>, StoreError> {
    let mut stmt = conn.prepare(&format!("{ACCOUNT_SELECT} ORDER BY id"))?;
    let rows = stmt.query_map([], account_row)?;
    let mut result = Vec::new();
    for row in rows {
        let (id, name, broker, kind) = row?;
        result.push(build_account(id, name, broker, &kind)?);
    }
    Ok(result)
}
