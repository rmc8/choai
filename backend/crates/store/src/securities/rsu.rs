use rusqlite::{Connection, OptionalExtension, params};

use choai_core::securities::{NewRsuVest, RsuVest};
use choai_core::{FxAmount, Yen};

use super::accounts::get_account;
use super::instruments::get_instrument;
use super::{RSU_SELECT, fx_columns, parse_currency, parse_date, parse_fx};
use crate::error::StoreError;

type RsuRow = (
    i64,
    i64,
    i64,
    String,
    i64,
    Option<i64>,
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
    i64,
    i64,
    i64,
    i64,
    Option<String>,
);

fn rsu_row(row: &rusqlite::Row<'_>) -> Result<RsuRow, rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
        row.get(14)?,
        row.get(15)?,
        row.get(16)?,
        row.get(17)?,
        row.get(18)?,
        row.get(19)?,
        row.get(20)?,
        row.get(21)?,
        row.get(22)?,
        row.get(23)?,
        row.get(24)?,
    ))
}

fn map_rsu_row(row: RsuRow) -> Result<RsuVest, StoreError> {
    let (
        id,
        account_id,
        instrument_id,
        vested_on,
        shares,
        fair_value_minor,
        gross_minor,
        currency,
        fx_rate_date,
        fx_kind,
        fx_source,
        fx_numerator,
        fx_denominator,
        fx_rounding,
        cost_fx_rate_date,
        cost_fx_kind,
        cost_fx_source,
        cost_fx_numerator,
        cost_fx_denominator,
        cost_fx_rounding,
        yen_amount,
        yen_cost_amount,
        foreign_tax_minor,
        yen_foreign_tax,
        memo,
    ) = row;
    let currency = parse_currency(&currency)?;
    Ok(RsuVest {
        id,
        account_id,
        instrument_id,
        vested_on: parse_date(&vested_on)?,
        shares,
        fair_value: fair_value_minor.map(|minor| FxAmount::new(currency, minor)),
        gross_amount: FxAmount::new(currency, gross_minor),
        fx: parse_fx((
            fx_rate_date,
            fx_kind,
            fx_source,
            fx_numerator,
            fx_denominator,
            fx_rounding,
        ))?,
        cost_fx: parse_fx((
            cost_fx_rate_date,
            cost_fx_kind,
            cost_fx_source,
            cost_fx_numerator,
            cost_fx_denominator,
            cost_fx_rounding,
        ))?,
        yen_amount: Yen::new(yen_amount),
        yen_cost_amount: Yen::new(yen_cost_amount),
        foreign_tax: FxAmount::new(currency, foreign_tax_minor),
        yen_foreign_tax: Yen::new(yen_foreign_tax),
        memo,
    })
}

/// RSU 受給を登録する。口座・銘柄を取得して検証・円換算し、円換算額を固定して保存する。
///
/// # Errors
///
/// 口座が無い（[`StoreError::SecuritiesAccountNotFound`]）、銘柄が無い
/// （[`StoreError::SecuritiesInstrumentNotFound`]）、検証失敗
/// （[`StoreError::Securities`]）、`SQLite` エラー。
pub fn insert_rsu_vest(conn: &Connection, input: &NewRsuVest) -> Result<RsuVest, StoreError> {
    if get_account(conn, input.account_id)?.is_none() {
        return Err(StoreError::SecuritiesAccountNotFound(input.account_id));
    }
    let instrument = get_instrument(conn, input.instrument_id)?.ok_or(
        StoreError::SecuritiesInstrumentNotFound(input.instrument_id),
    )?;
    let vest = RsuVest::new(0, input.clone(), &instrument)?;
    let fx = fx_columns(vest.fx.as_ref());
    let cost_fx = fx_columns(vest.cost_fx.as_ref());
    conn.execute(
        "INSERT INTO rsu_vests
           (account_id, instrument_id, vested_on, shares, fair_value_minor, gross_minor, currency,
            fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
            cost_fx_rate_date, cost_fx_kind, cost_fx_source, cost_fx_numerator,
            cost_fx_denominator, cost_fx_rounding, yen_amount, yen_cost_amount,
            foreign_tax_minor, yen_foreign_tax, memo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)",
        params![
            vest.account_id,
            vest.instrument_id,
            vest.vested_on.as_str(),
            vest.shares,
            vest.fair_value.map(FxAmount::minor_units),
            vest.gross_amount.minor_units(),
            vest.gross_amount.currency().code(),
            fx.0,
            fx.1,
            fx.2,
            fx.3,
            fx.4,
            fx.5,
            cost_fx.0,
            cost_fx.1,
            cost_fx.2,
            cost_fx.3,
            cost_fx.4,
            cost_fx.5,
            vest.yen_amount.as_i64(),
            vest.yen_cost_amount.as_i64(),
            vest.foreign_tax.minor_units(),
            vest.yen_foreign_tax.as_i64(),
            vest.memo.as_deref(),
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(RsuVest { id, ..vest })
}

/// RSU 受給を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_rsu_vest(conn: &Connection, id: i64) -> Result<Option<RsuVest>, StoreError> {
    let row = conn
        .query_row(&format!("{RSU_SELECT} WHERE id = ?1"), [id], rsu_row)
        .optional()?;
    row.map(map_rsu_row).transpose()
}

/// RSU 受給の一覧を `vested_on` 昇順、次に ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_rsu_vests(conn: &Connection) -> Result<Vec<RsuVest>, StoreError> {
    let mut stmt = conn.prepare(&format!("{RSU_SELECT} ORDER BY vested_on, id"))?;
    let rows = stmt.query_map([], rsu_row)?;
    let mut result = Vec::new();
    for row in rows {
        result.push(map_rsu_row(row?)?);
    }
    Ok(result)
}

/// RSU 受給を削除する（訂正は削除→再登録）。
///
/// # Errors
///
/// RSU 受給が無い（[`StoreError::SecuritiesRsuVestNotFound`]）、`SQLite` エラー。
pub fn delete_rsu_vest(conn: &Connection, id: i64) -> Result<(), StoreError> {
    let changed = conn.execute("DELETE FROM rsu_vests WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(StoreError::SecuritiesRsuVestNotFound(id));
    }
    Ok(())
}
