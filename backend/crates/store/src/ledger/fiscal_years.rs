use rusqlite::{Connection, OptionalExtension};

use choai_core::{FiscalYear, FiscalYearStatus, TaxYear};

use crate::error::StoreError;
use crate::ledger::parse_tax_year;

fn parse_status(value: &str) -> Result<FiscalYearStatus, StoreError> {
    FiscalYearStatus::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid fiscal year status: {value}")))
}

fn from_row(year: i64, status: &str) -> Result<FiscalYear, StoreError> {
    Ok(FiscalYear::new(
        parse_tax_year(year)?,
        parse_status(status)?,
    ))
}

/// 会計年度を作る（状態は `open`）。
///
/// # Errors
///
/// 既に存在する場合は [`StoreError::FiscalYearAlreadyExists`]。
pub fn create_fiscal_year(conn: &Connection, year: TaxYear) -> Result<FiscalYear, StoreError> {
    if get_fiscal_year(conn, year)?.is_some() {
        return Err(StoreError::FiscalYearAlreadyExists(year.year()));
    }
    conn.execute(
        "INSERT INTO fiscal_years (year, status) VALUES (?1, 'open')",
        [year.year()],
    )?;
    Ok(FiscalYear::new(year, FiscalYearStatus::Open))
}

/// 会計年度を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_fiscal_year(conn: &Connection, year: TaxYear) -> Result<Option<FiscalYear>, StoreError> {
    let row = conn
        .query_row(
            "SELECT year, status FROM fiscal_years WHERE year = ?1",
            [year.year()],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    match row {
        Some((year_value, status)) => Ok(Some(from_row(year_value, &status)?)),
        None => Ok(None),
    }
}

/// 会計年度の一覧を年昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_fiscal_years(conn: &Connection) -> Result<Vec<FiscalYear>, StoreError> {
    let mut stmt = conn.prepare("SELECT year, status FROM fiscal_years ORDER BY year")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut result = Vec::new();
    for row in rows {
        let (year_value, status) = row?;
        result.push(from_row(year_value, &status)?);
    }
    Ok(result)
}

/// 会計年度の状態を変更する（`open` / `closed` のどちらへも遷移可能）。
///
/// # Errors
///
/// 会計年度が存在しない場合は [`StoreError::FiscalYearNotFound`]。
pub fn set_fiscal_year_status(
    conn: &Connection,
    year: TaxYear,
    status: FiscalYearStatus,
) -> Result<FiscalYear, StoreError> {
    let changed = conn.execute(
        "UPDATE fiscal_years SET status = ?1 WHERE year = ?2",
        rusqlite::params![status.as_str(), year.year()],
    )?;
    if changed == 0 {
        return Err(StoreError::FiscalYearNotFound(year.year()));
    }
    Ok(FiscalYear::new(year, status))
}

pub(crate) fn ensure_exists(conn: &Connection, year: TaxYear) -> Result<(), StoreError> {
    if get_fiscal_year(conn, year)?.is_none() {
        return Err(StoreError::FiscalYearNotFound(year.year()));
    }
    Ok(())
}

pub(crate) fn ensure_open(conn: &Connection, year: TaxYear) -> Result<(), StoreError> {
    match get_fiscal_year(conn, year)? {
        None => Err(StoreError::FiscalYearNotFound(year.year())),
        Some(fiscal_year) if fiscal_year.status == FiscalYearStatus::Closed => {
            Err(StoreError::FiscalYearClosed(year.year()))
        }
        Some(_) => Ok(()),
    }
}
