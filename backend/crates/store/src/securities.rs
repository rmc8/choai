//! 証券台帳（口座・銘柄・取引・収益・RSU 受給）の永続化。

use rusqlite::{Connection, OptionalExtension, params};

use choai_core::securities::{
    AccountKind, CarryoverLoss, FxConversion, IncomeKind, InstrumentKind, NewRsuVest,
    NewSecuritiesAccount, NewSecuritiesIncome, NewSecuritiesInstrument, NewSecuritiesTransaction,
    RsuVest, SecuritiesAccount, SecuritiesError, SecuritiesIncome, SecuritiesInstrument,
    SecuritiesTransaction, TransactionKind, validate_account, validate_instrument,
};
use choai_core::{Currency, FxAmount, FxRounding, IsoDate, RateKind, TaxYear, Yen};

use crate::error::StoreError;

const ACCOUNT_SELECT: &str = "SELECT id, name, broker, kind FROM securities_accounts";
const INSTRUMENT_SELECT: &str =
    "SELECT id, symbol, name, kind, currency FROM securities_instruments";
const TRANSACTION_SELECT: &str =
    "SELECT id, account_id, instrument_id, kind, trade_date, contract_date, quantity, price_minor,
            gross_minor, fee_minor, currency, fx_rate_date, fx_kind, fx_source, fx_numerator,
            fx_denominator, fx_rounding, yen_gross_amount, yen_fee, withholding_tax, memo
     FROM securities_transactions";
const INCOME_SELECT: &str =
    "SELECT id, account_id, instrument_id, kind, paid_on, gross_minor, foreign_tax_minor,
            currency, fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
            yen_gross_amount, yen_foreign_tax, withholding_tax, memo
     FROM securities_income";
const RSU_SELECT: &str =
    "SELECT id, account_id, instrument_id, vested_on, shares, fair_value_minor, gross_minor,
            currency, fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
            cost_fx_rate_date, cost_fx_kind, cost_fx_source, cost_fx_numerator, cost_fx_denominator,
            cost_fx_rounding, yen_amount, yen_cost_amount, memo
     FROM rsu_vests";

type FxRow = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
);

type TransactionRow = (
    i64,
    i64,
    i64,
    String,
    String,
    Option<String>,
    i64,
    Option<i64>,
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
    Option<String>,
);

fn parse_date(value: &str) -> Result<IsoDate, StoreError> {
    IsoDate::new(value).map_err(|err| StoreError::InvalidData(err.to_string()))
}

fn parse_currency(value: &str) -> Result<Currency, StoreError> {
    Currency::parse_code(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid currency: {value}")))
}

fn parse_rate_kind(value: &str) -> Result<RateKind, StoreError> {
    RateKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid rate kind: {value}")))
}

fn rounding_str(rounding: FxRounding) -> &'static str {
    if rounding == FxRounding::Floor {
        "floor"
    } else {
        "ceil"
    }
}

fn parse_rounding(value: &str) -> Result<FxRounding, StoreError> {
    match value {
        "floor" => Ok(FxRounding::Floor),
        "ceil" => Ok(FxRounding::Ceil),
        other => Err(StoreError::InvalidData(format!(
            "invalid fx rounding: {other}"
        ))),
    }
}

fn parse_fx(row: FxRow) -> Result<Option<FxConversion>, StoreError> {
    match row {
        (None, None, None, None, None, None) => Ok(None),
        (
            Some(rate_date),
            Some(kind),
            Some(source),
            Some(numerator),
            Some(denominator),
            Some(rounding),
        ) => Ok(Some(FxConversion {
            rate_date: parse_date(&rate_date)?,
            kind: parse_rate_kind(&kind)?,
            source,
            numerator,
            denominator,
            rounding: parse_rounding(&rounding)?,
        })),
        _ => Err(StoreError::InvalidData(
            "fx conversion columns are incomplete".to_owned(),
        )),
    }
}

type FxColumns<'a> = (
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<i64>,
    Option<i64>,
    Option<&'a str>,
);

fn fx_columns(fx: Option<&FxConversion>) -> FxColumns<'_> {
    match fx {
        Some(fx) => (
            Some(fx.rate_date.as_str()),
            Some(fx.kind.as_str()),
            Some(fx.source.as_str()),
            Some(fx.numerator),
            Some(fx.denominator),
            Some(rounding_str(fx.rounding)),
        ),
        None => (None, None, None, None, None, None),
    }
}

fn parse_account_kind(value: &str) -> Result<AccountKind, StoreError> {
    AccountKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid account kind: {value}")))
}

fn parse_instrument_kind(value: &str) -> Result<InstrumentKind, StoreError> {
    InstrumentKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid instrument kind: {value}")))
}

fn parse_transaction_kind(value: &str) -> Result<TransactionKind, StoreError> {
    TransactionKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid transaction kind: {value}")))
}

fn parse_income_kind(value: &str) -> Result<IncomeKind, StoreError> {
    IncomeKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid income kind: {value}")))
}

fn account_row(row: &rusqlite::Row<'_>) -> Result<(i64, String, String, String), rusqlite::Error> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
}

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
            cost_fx_denominator, cost_fx_rounding, yen_amount, yen_cost_amount, memo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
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

const CARRYOVER_SELECT: &str = "SELECT tax_year, amount FROM securities_loss_carryovers";

fn map_carryover_row(row: (i64, i64)) -> Result<CarryoverLoss, StoreError> {
    let (year, amount) = row;
    let year = i32::try_from(year)
        .map_err(|_| StoreError::InvalidData(format!("invalid carryover year: {year}")))?;
    let tax_year = TaxYear::new(year).map_err(|err| StoreError::InvalidData(err.to_string()))?;
    Ok(CarryoverLoss {
        year: tax_year,
        amount: Yen::new(amount),
    })
}

/// 繰越損失の残高一覧を年昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_loss_carryovers(conn: &Connection) -> Result<Vec<CarryoverLoss>, StoreError> {
    let mut stmt = conn.prepare(&format!("{CARRYOVER_SELECT} ORDER BY tax_year"))?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    let mut result = Vec::new();
    for row in rows {
        result.push(map_carryover_row(row?)?);
    }
    Ok(result)
}

/// 繰越損失の残高を登録・更新する（年分キー）。金額は正でなければならない。
///
/// # Errors
///
/// 金額が正でない（[`StoreError::Securities`] / [`SecuritiesError::NonPositiveCarryoverAmount`]）、
/// `SQLite` エラー。
pub fn upsert_loss_carryover(
    conn: &Connection,
    loss: &CarryoverLoss,
) -> Result<CarryoverLoss, StoreError> {
    if loss.amount.as_i64() <= 0 {
        return Err(StoreError::Securities(
            SecuritiesError::NonPositiveCarryoverAmount {
                year: loss.year.year(),
                amount: loss.amount.as_i64(),
            },
        ));
    }
    conn.execute(
        "INSERT INTO securities_loss_carryovers (tax_year, amount) VALUES (?1, ?2)
         ON CONFLICT(tax_year) DO UPDATE SET amount = excluded.amount",
        params![i64::from(loss.year.year()), loss.amount.as_i64()],
    )?;
    Ok(loss.clone())
}

/// 繰越損失の残高を削除する。
///
/// # Errors
///
/// 残高が無い（[`StoreError::SecuritiesCarryoverNotFound`]）、`SQLite` エラー。
pub fn delete_loss_carryover(conn: &Connection, year: i32) -> Result<(), StoreError> {
    let changed = conn.execute(
        "DELETE FROM securities_loss_carryovers WHERE tax_year = ?1",
        [i64::from(year)],
    )?;
    if changed == 0 {
        return Err(StoreError::SecuritiesCarryoverNotFound(year));
    }
    Ok(())
}
