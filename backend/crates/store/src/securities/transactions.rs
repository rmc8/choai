use rusqlite::{Connection, OptionalExtension, params};

use choai_core::securities::{NewSecuritiesTransaction, SecuritiesTransaction};
use choai_core::{FxAmount, Yen};

use super::accounts::get_account;
use super::instruments::get_instrument;
use super::{
    TRANSACTION_SELECT, TransactionRow, fx_columns, parse_currency, parse_date, parse_fx,
    parse_transaction_kind,
};
use crate::error::StoreError;

fn transaction_row(row: &rusqlite::Row<'_>) -> Result<TransactionRow, rusqlite::Error> {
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
    ))
}

fn map_transaction_row(row: TransactionRow) -> Result<SecuritiesTransaction, StoreError> {
    let (
        id,
        account_id,
        instrument_id,
        kind,
        trade_date,
        contract_date,
        quantity,
        price_minor,
        gross_minor,
        fee_minor,
        currency,
        fx_rate_date,
        fx_kind,
        fx_source,
        fx_numerator,
        fx_denominator,
        fx_rounding,
        yen_gross_amount,
        yen_fee,
        withholding_tax,
        memo,
    ) = row;
    let currency = parse_currency(&currency)?;
    Ok(SecuritiesTransaction {
        id,
        account_id,
        instrument_id,
        kind: parse_transaction_kind(&kind)?,
        trade_date: parse_date(&trade_date)?,
        contract_date: contract_date.as_deref().map(parse_date).transpose()?,
        quantity,
        price: price_minor.map(|minor| FxAmount::new(currency, minor)),
        gross_amount: FxAmount::new(currency, gross_minor),
        fee: FxAmount::new(currency, fee_minor),
        fx: parse_fx((
            fx_rate_date,
            fx_kind,
            fx_source,
            fx_numerator,
            fx_denominator,
            fx_rounding,
        ))?,
        yen_gross_amount: Yen::new(yen_gross_amount),
        yen_fee: Yen::new(yen_fee),
        withholding_tax: Yen::new(withholding_tax),
        memo,
    })
}

/// 取引を登録する。口座・銘柄を取得して検証・円換算し、`yen_gross_amount` /
/// `yen_fee` を固定して保存する。
///
/// # Errors
///
/// 口座が無い（[`StoreError::SecuritiesAccountNotFound`]）、銘柄が無い
/// （[`StoreError::SecuritiesInstrumentNotFound`]）、検証失敗
/// （[`StoreError::Securities`]）、`SQLite` エラー。
pub fn insert_transaction(
    conn: &Connection,
    input: &NewSecuritiesTransaction,
) -> Result<SecuritiesTransaction, StoreError> {
    let account = get_account(conn, input.account_id)?
        .ok_or(StoreError::SecuritiesAccountNotFound(input.account_id))?;
    let instrument = get_instrument(conn, input.instrument_id)?.ok_or(
        StoreError::SecuritiesInstrumentNotFound(input.instrument_id),
    )?;
    let tx = SecuritiesTransaction::new(0, input.clone(), &instrument, &account)?;
    let fx = fx_columns(tx.fx.as_ref());
    conn.execute(
        "INSERT INTO securities_transactions
           (account_id, instrument_id, kind, trade_date, contract_date, quantity, price_minor,
            gross_minor, fee_minor, currency, fx_rate_date, fx_kind, fx_source, fx_numerator,
            fx_denominator, fx_rounding, yen_gross_amount, yen_fee, withholding_tax, memo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)",
        params![
            tx.account_id,
            tx.instrument_id,
            tx.kind.as_str(),
            tx.trade_date.as_str(),
            tx.contract_date.as_ref().map(choai_core::IsoDate::as_str),
            tx.quantity,
            tx.price.map(FxAmount::minor_units),
            tx.gross_amount.minor_units(),
            tx.fee.minor_units(),
            tx.gross_amount.currency().code(),
            fx.0,
            fx.1,
            fx.2,
            fx.3,
            fx.4,
            fx.5,
            tx.yen_gross_amount.as_i64(),
            tx.yen_fee.as_i64(),
            tx.withholding_tax.as_i64(),
            tx.memo.as_deref(),
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok(SecuritiesTransaction { id, ..tx })
}

/// 取引を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_transaction(
    conn: &Connection,
    id: i64,
) -> Result<Option<SecuritiesTransaction>, StoreError> {
    let row = conn
        .query_row(
            &format!("{TRANSACTION_SELECT} WHERE id = ?1"),
            [id],
            transaction_row,
        )
        .optional()?;
    row.map(map_transaction_row).transpose()
}

/// 取引の一覧を `trade_date` 昇順、次に ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_transactions(conn: &Connection) -> Result<Vec<SecuritiesTransaction>, StoreError> {
    let mut stmt = conn.prepare(&format!("{TRANSACTION_SELECT} ORDER BY trade_date, id"))?;
    let rows = stmt.query_map([], transaction_row)?;
    let mut result = Vec::new();
    for row in rows {
        result.push(map_transaction_row(row?)?);
    }
    Ok(result)
}

/// 取引を削除する（訂正は削除→再登録）。
///
/// # Errors
///
/// 取引が無い（[`StoreError::SecuritiesTransactionNotFound`]）、`SQLite` エラー。
pub fn delete_transaction(conn: &Connection, id: i64) -> Result<(), StoreError> {
    let changed = conn.execute("DELETE FROM securities_transactions WHERE id = ?1", [id])?;
    if changed == 0 {
        return Err(StoreError::SecuritiesTransactionNotFound(id));
    }
    Ok(())
}
