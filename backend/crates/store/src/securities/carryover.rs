use rusqlite::{Connection, params};

use choai_core::securities::{CarryoverLoss, SecuritiesError};
use choai_core::tax::{ForeignTaxCarryover, TaxError};
use choai_core::{TaxYear, Yen};

use crate::error::StoreError;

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

const FOREIGN_CARRYOVER_SELECT: &str =
    "SELECT tax_year, excess, income_margin, prefectural_margin, municipal_margin
     FROM foreign_tax_carryovers";

fn map_foreign_carryover_row(
    row: (i64, i64, i64, i64, i64),
) -> Result<ForeignTaxCarryover, StoreError> {
    let (year, excess, income_margin, prefectural_margin, municipal_margin) = row;
    let year = i32::try_from(year)
        .map_err(|_| StoreError::InvalidData(format!("invalid foreign carryover year: {year}")))?;
    let tax_year = TaxYear::new(year).map_err(|err| StoreError::InvalidData(err.to_string()))?;
    Ok(ForeignTaxCarryover {
        year: tax_year,
        excess: Yen::new(excess),
        income_margin: Yen::new(income_margin),
        prefectural_margin: Yen::new(prefectural_margin),
        municipal_margin: Yen::new(municipal_margin),
    })
}

/// 外国税額控除の繰越残高一覧を年昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_foreign_tax_carryovers(
    conn: &Connection,
) -> Result<Vec<ForeignTaxCarryover>, StoreError> {
    let mut stmt = conn.prepare(&format!("{FOREIGN_CARRYOVER_SELECT} ORDER BY tax_year"))?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, i64>(4)?,
        ))
    })?;
    let mut result = Vec::new();
    for row in rows {
        result.push(map_foreign_carryover_row(row?)?);
    }
    Ok(result)
}

/// 外国税額控除の繰越残高を登録・更新する（年分キー）。
///
/// # Errors
///
/// 金額が負・全項目 0（[`StoreError::Tax`]）、`SQLite` エラー。
pub fn upsert_foreign_tax_carryover(
    conn: &Connection,
    carryover: &ForeignTaxCarryover,
) -> Result<ForeignTaxCarryover, StoreError> {
    let fields = [
        ("excess", carryover.excess),
        ("income_margin", carryover.income_margin),
        ("prefectural_margin", carryover.prefectural_margin),
        ("municipal_margin", carryover.municipal_margin),
    ];
    for (field, value) in fields {
        if value < Yen::ZERO {
            return Err(TaxError::NegativeAmount { field, value }.into());
        }
    }
    if carryover.is_zero() {
        return Err(TaxError::ForeignTaxCarryoverEmpty(carryover.year.year()).into());
    }
    conn.execute(
        "INSERT INTO foreign_tax_carryovers
           (tax_year, excess, income_margin, prefectural_margin, municipal_margin)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(tax_year) DO UPDATE SET
           excess = excluded.excess,
           income_margin = excluded.income_margin,
           prefectural_margin = excluded.prefectural_margin,
           municipal_margin = excluded.municipal_margin",
        params![
            i64::from(carryover.year.year()),
            carryover.excess.as_i64(),
            carryover.income_margin.as_i64(),
            carryover.prefectural_margin.as_i64(),
            carryover.municipal_margin.as_i64(),
        ],
    )?;
    Ok(carryover.clone())
}

/// 外国税額控除の繰越残高を削除する。
///
/// # Errors
///
/// 残高が無い（[`StoreError::ForeignTaxCarryoverNotFound`]）、`SQLite` エラー。
pub fn delete_foreign_tax_carryover(conn: &Connection, year: i32) -> Result<(), StoreError> {
    let changed = conn.execute(
        "DELETE FROM foreign_tax_carryovers WHERE tax_year = ?1",
        [i64::from(year)],
    )?;
    if changed == 0 {
        return Err(StoreError::ForeignTaxCarryoverNotFound(year));
    }
    Ok(())
}
