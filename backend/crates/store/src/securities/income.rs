use rusqlite::{Connection, OptionalExtension, params};

use choai_core::securities::{NewSecuritiesIncome, SecuritiesIncome};
use choai_core::{FxAmount, Yen};

use super::accounts::get_account;
use super::instruments::get_instrument;
use super::{INCOME_SELECT, fx_columns, parse_currency, parse_date, parse_fx, parse_income_kind};
use crate::error::StoreError;

type IncomeRow = (
    i64,
    i64,
    i64,
    String,
    String,
    i64,
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
    i64,
    i64,
    i64,
    Option<String>,
);

fn income_row(row: &rusqlite::Row<'_>) -> Result<IncomeRow, rusqlite::Error> {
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
    ))
}

fn map_income_row(row: IncomeRow) -> Result<SecuritiesIncome, StoreError> {
    let (
        id,
        account_id,
        instrument_id,
        kind,
        paid_on,
        gross_minor,
        foreign_tax_minor,
        currency,
        fx_rate_date,
        fx_kind,
        fx_source,
        fx_numerator,
        fx_denominator,
        fx_rounding,
        yen_gross_amount,
        yen_foreign_tax,
        withholding_tax,
        memo,
    ) = row;
    let currency = parse_currency(&currency)?;
    Ok(SecuritiesIncome {
        id,
        account_id,
        instrument_id,
        kind: parse_income_kind(&kind)?,
        paid_on: parse_date(&paid_on)?,
        gross_amount: FxAmount::new(currency, gross_minor),
        foreign_tax: FxAmount::new(currency, foreign_tax_minor),
        fx: parse_fx((
            fx_rate_date,
            fx_kind,
            fx_source,
            fx_numerator,
            fx_denominator,
            fx_rounding,
        ))?,
        yen_gross_amount: Yen::new(yen_gross_amount),
        yen_foreign_tax: Yen::new(yen_foreign_tax),
        withholding_tax: Yen::new(withholding_tax),
        memo,
    })
}

/// 収益を登録する。口座・銘柄を取得して検証・円換算し、円換算額を固定して保存する。
///
/// # Errors
///
/// 口座が無い（[`StoreError::SecuritiesAccountNotFound`]）、銘柄が無い
/// （[`StoreError::SecuritiesInstrumentNotFound`]）、検証失敗
/// （[`StoreError::Securities`]）、`SQLite` エラー。
pub fn insert_income(
    conn: &Connection,
    input: &NewSecuritiesIncome,
) -> Result<SecuritiesIncome, StoreError> {
    let account = get_account(conn, input.account_id)?
        .ok_or(StoreError::SecuritiesAccountNotFound(input.account_id))?;
    let instrument = get_instrument(conn, input.instrument_id)?.ok_or(
        StoreError::SecuritiesInstrumentNotFound(input.instrument_id),
    )?;
    let income = SecuritiesIncome::new(0, input.clone(), &instrument, &account)?;
    let fx = fx_columns(income.fx.as_ref());
    conn.execute(
        "INSERT INTO securities_income
           (account_id, instrument_id, kind, paid_on, gross_minor, foreign_tax_minor, currency,
            fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
            yen_gross_amount, yen_foreign_tax, withholding_tax, memo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            income.account_id,
            income.instrument_id,
            income.kind.as_str(),
            income.paid_on.as_str(),
            income.gross_amount.minor_units(),
            income.foreign_tax.minor_units(),
            income.gross_amount.currency().code(),
            fx.0,
            fx.1,
            fx.2,
            fx.3,
            fx.4,
            fx.5,
            income.yen_gross_amount.as_i64(),
            income.yen_foreign_tax.as_i64(),
            income.withholding_tax.as_i64(),
            income.memo.as_deref(),
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(SecuritiesIncome { id, ..income })
}

/// 収益を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_income(conn: &Connection, id: i64) -> Result<Option<SecuritiesIncome>, StoreError> {
    let row = conn
        .query_row(&format!("{INCOME_SELECT} WHERE id = ?1"), [id], income_row)
        .optional()?;
    row.map(map_income_row).transpose()
}

/// 収益の一覧を `paid_on` 昇順、次に ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_income(conn: &Connection) -> Result<Vec<SecuritiesIncome>, StoreError> {
    let mut stmt = conn.prepare(&format!("{INCOME_SELECT} ORDER BY paid_on, id"))?;
    let rows = stmt.query_map([], income_row)?;
    let mut result = Vec::new();
    for row in rows {
        result.push(map_income_row(row?)?);
    }
    Ok(result)
}

/// 収益を削除する（訂正は削除→再登録）。
///
/// # Errors
///
/// 収益が無い（[`StoreError::SecuritiesIncomeNotFound`]）、`SQLite` エラー。
pub fn delete_income(conn: &Connection, id: i64) -> Result<(), StoreError> {
    let changed = conn.execute("DELETE FROM securities_income WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(StoreError::SecuritiesIncomeNotFound(id));
    }
    Ok(())
}
