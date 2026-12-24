use rusqlite::{Connection, OptionalExtension, params};

use choai_core::securities::{NewSecuritiesInstrument, SecuritiesInstrument, validate_instrument};

use super::{INSTRUMENT_SELECT, parse_currency, parse_instrument_kind};
use crate::error::StoreError;

fn instrument_row(
    row: &rusqlite::Row<'_>,
) -> Result<(i64, String, String, String, String), rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
    ))
}
fn build_instrument(
    id: i64,
    symbol: String,
    name: String,
    kind: &str,
    currency: &str,
) -> Result<SecuritiesInstrument, StoreError> {
    Ok(SecuritiesInstrument {
        id,
        symbol,
        name,
        kind: parse_instrument_kind(kind)?,
        currency: parse_currency(currency)?,
    })
}

/// 銘柄を登録する。
///
/// # Errors
///
/// 入力検証失敗、`symbol` の重複（[`StoreError::SecuritiesInstrumentAlreadyExists`]）、
/// `SQLite` エラー。
pub fn insert_instrument(
    conn: &Connection,
    input: &NewSecuritiesInstrument,
) -> Result<SecuritiesInstrument, StoreError> {
    validate_instrument(input)?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM securities_instruments WHERE symbol = ?1)",
        [input.symbol.as_str()],
        |row| row.get(0),
    )?;
    if exists {
        return Err(StoreError::SecuritiesInstrumentAlreadyExists(
            input.symbol.clone(),
        ));
    }
    conn.execute(
        "INSERT INTO securities_instruments (symbol, name, kind, currency) VALUES (?1, ?2, ?3, ?4)",
        params![
            input.symbol,
            input.name,
            input.kind.as_str(),
            input.currency.code()
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(SecuritiesInstrument {
        id,
        symbol: input.symbol.clone(),
        name: input.name.clone(),
        kind: input.kind,
        currency: input.currency,
    })
}

/// 銘柄を削除する。取引・収益・RSU から参照されていれば拒否する。
///
/// # Errors
///
/// 銘柄が無い（[`StoreError::SecuritiesInstrumentNotFound`]）、参照中
/// （[`StoreError::SecuritiesInstrumentInUse`]）、`SQLite` エラー。
pub fn delete_instrument(conn: &Connection, id: i64) -> Result<(), StoreError> {
    if get_instrument(conn, id)?.is_none() {
        return Err(StoreError::SecuritiesInstrumentNotFound(id));
    }
    let in_use: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM securities_transactions WHERE instrument_id = ?1)
             OR EXISTS(SELECT 1 FROM securities_income WHERE instrument_id = ?1)
             OR EXISTS(SELECT 1 FROM rsu_vests WHERE instrument_id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if in_use {
        return Err(StoreError::SecuritiesInstrumentInUse(id));
    }
    conn.execute("DELETE FROM securities_instruments WHERE id = ?1", [id])?;
    Ok(())
}

/// 銘柄を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_instrument(
    conn: &Connection,
    id: i64,
) -> Result<Option<SecuritiesInstrument>, StoreError> {
    let row = conn
        .query_row(
            &format!("{INSTRUMENT_SELECT} WHERE id = ?1"),
            [id],
            instrument_row,
        )
        .optional()?;
    row.map(|(id, symbol, name, kind, currency)| {
        build_instrument(id, symbol, name, &kind, &currency)
    })
    .transpose()
}

/// 銘柄の一覧を ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_instruments(conn: &Connection) -> Result<Vec<SecuritiesInstrument>, StoreError> {
    let mut stmt = conn.prepare(&format!("{INSTRUMENT_SELECT} ORDER BY id"))?;
    let rows = stmt.query_map([], instrument_row)?;
    let mut result = Vec::new();
    for row in rows {
        let (id, symbol, name, kind, currency) = row?;
        result.push(build_instrument(id, symbol, name, &kind, &currency)?);
    }
    Ok(result)
}
