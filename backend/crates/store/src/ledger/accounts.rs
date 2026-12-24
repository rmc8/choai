use rusqlite::{Connection, OptionalExtension};

use choai_core::{Account, AccountCategory};

use crate::error::StoreError;

fn parse_category(value: &str) -> Result<AccountCategory, StoreError> {
    AccountCategory::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid account category: {value}")))
}

fn from_row(code: String, name: String, category: &str) -> Result<Account, StoreError> {
    Account::new(code, name, parse_category(category)?)
        .map_err(|err| StoreError::InvalidData(err.to_string()))
}

/// 勘定科目を登録する。
///
/// # Errors
///
/// 検証に失敗した場合は [`StoreError::Ledger`]、既存コードは
/// [`StoreError::AccountAlreadyExists`]。
pub fn insert_account(conn: &Connection, account: &Account) -> Result<(), StoreError> {
    let validated = Account::new(account.code.clone(), account.name.clone(), account.category)?;
    if get_account(conn, &validated.code)?.is_some() {
        return Err(StoreError::AccountAlreadyExists(validated.code));
    }
    conn.execute(
        "INSERT INTO accounts (code, name, category) VALUES (?1, ?2, ?3)",
        rusqlite::params![validated.code, validated.name, validated.category.as_str()],
    )?;
    Ok(())
}

/// 勘定科目名を変更する（コードと区分は不変）。
///
/// # Errors
///
/// 存在しない場合は [`StoreError::AccountNotFound`]、検証失敗は [`StoreError::Ledger`]。
pub fn update_account_name(
    conn: &Connection,
    code: &str,
    name: &str,
) -> Result<Account, StoreError> {
    let existing =
        get_account(conn, code)?.ok_or_else(|| StoreError::AccountNotFound(code.to_owned()))?;
    let updated = Account::new(existing.code.clone(), name, existing.category)?;
    conn.execute(
        "UPDATE accounts SET name = ?1 WHERE code = ?2",
        rusqlite::params![updated.name, updated.code],
    )?;
    Ok(updated)
}

/// 勘定科目を削除する。期首残高・仕訳明細から参照されていれば拒否する。
///
/// # Errors
///
/// 存在しない場合は [`StoreError::AccountNotFound`]、参照中は [`StoreError::AccountInUse`]。
pub fn delete_account(conn: &Connection, code: &str) -> Result<(), StoreError> {
    if get_account(conn, code)?.is_none() {
        return Err(StoreError::AccountNotFound(code.to_owned()));
    }
    let in_use: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM opening_balances WHERE account_code = ?1)
             OR EXISTS(SELECT 1 FROM journal_lines WHERE account_code = ?1)",
        [code],
        |row| row.get(0),
    )?;
    if in_use {
        return Err(StoreError::AccountInUse(code.to_owned()));
    }
    conn.execute("DELETE FROM accounts WHERE code = ?1", [code])?;
    Ok(())
}

/// 勘定科目を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_account(conn: &Connection, code: &str) -> Result<Option<Account>, StoreError> {
    let row = conn
        .query_row(
            "SELECT code, name, category FROM accounts WHERE code = ?1",
            [code],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    match row {
        Some((code, name, category)) => Ok(Some(from_row(code, name, &category)?)),
        None => Ok(None),
    }
}

/// 勘定科目の一覧をコード昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_accounts(conn: &Connection) -> Result<Vec<Account>, StoreError> {
    let mut stmt = conn.prepare("SELECT code, name, category FROM accounts ORDER BY code")?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (code, name, category) = row?;
        result.push(from_row(code, name, &category)?);
    }
    Ok(result)
}
