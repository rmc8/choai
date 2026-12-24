use rusqlite::{Connection, Transaction};

use choai_core::{OpeningBalance, Side, TaxYear, Yen, validate_opening_balances};

use crate::error::StoreError;
use crate::ledger::fiscal_years;
use crate::ledger::parse_tax_year;

fn parse_side(value: &str) -> Result<Side, StoreError> {
    Side::parse(value).ok_or_else(|| StoreError::InvalidData(format!("invalid side: {value}")))
}

fn from_row(
    year: i64,
    code: String,
    side: &str,
    amount: i64,
) -> Result<OpeningBalance, StoreError> {
    Ok(OpeningBalance {
        fiscal_year: parse_tax_year(year)?,
        account_code: code,
        side: parse_side(side)?,
        amount: Yen::new(amount),
    })
}

/// 指定年度の期首残高を科目コード昇順で返す。
///
/// # Errors
///
/// 会計年度が存在しない場合は [`StoreError::FiscalYearNotFound`]。
pub fn list_opening_balances(
    conn: &Connection,
    year: TaxYear,
) -> Result<Vec<OpeningBalance>, StoreError> {
    fiscal_years::ensure_exists(conn, year)?;
    list_year(conn, year.year())
}

pub(crate) fn list_year(conn: &Connection, year: i32) -> Result<Vec<OpeningBalance>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT fiscal_year, account_code, side, amount
         FROM opening_balances WHERE fiscal_year = ?1 ORDER BY account_code",
    )?;
    let rows = stmt.query_map([year], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (year_value, code, side, amount) = row?;
        result.push(from_row(year_value, code, &side, amount)?);
    }
    Ok(result)
}

pub(crate) fn list_all(conn: &Connection) -> Result<Vec<OpeningBalance>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT fiscal_year, account_code, side, amount
         FROM opening_balances ORDER BY fiscal_year, account_code",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (year_value, code, side, amount) = row?;
        result.push(from_row(year_value, code, &side, amount)?);
    }
    Ok(result)
}

/// 指定年度の期首残高を一括置換する（空なら全削除）。
///
/// 会計年度は `open` であること、金額 > 0、科目重複なし、科目の存在、貸借合計一致を検証し、
/// 1 トランザクションで置換する。
///
/// # Errors
///
/// 会計年度が無い・閉じている、検証失敗、科目が無い場合は対応する `StoreError`。
pub fn set_opening_balances(
    conn: &mut Connection,
    year: TaxYear,
    balances: &[OpeningBalance],
) -> Result<(), StoreError> {
    let tx = conn.transaction()?;
    fiscal_years::ensure_open(&tx, year)?;
    for balance in balances {
        if balance.fiscal_year != year {
            return Err(StoreError::Ledger(
                choai_core::LedgerError::OpeningFiscalYearMismatch {
                    expected: year.year(),
                    actual: balance.fiscal_year.year(),
                },
            ));
        }
    }
    let accounts = crate::ledger::list_accounts(&tx)?;
    for balance in balances {
        if !accounts.iter().any(|a| a.code == balance.account_code) {
            return Err(StoreError::AccountNotFound(balance.account_code.clone()));
        }
    }
    validate_opening_balances(&accounts, balances)?;
    replace_rows(&tx, year, balances)?;
    tx.commit()?;
    Ok(())
}

fn replace_rows(
    tx: &Transaction<'_>,
    year: TaxYear,
    balances: &[OpeningBalance],
) -> Result<(), StoreError> {
    tx.execute(
        "DELETE FROM opening_balances WHERE fiscal_year = ?1",
        [year.year()],
    )?;
    let mut stmt = tx.prepare(
        "INSERT INTO opening_balances (fiscal_year, account_code, side, amount)
         VALUES (?1, ?2, ?3, ?4)",
    )?;
    for balance in balances {
        stmt.execute(rusqlite::params![
            year.year(),
            balance.account_code,
            balance.side.as_str(),
            balance.amount.as_i64()
        ])?;
    }
    Ok(())
}
