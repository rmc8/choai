//! 為替レート（`fx_rates`）のリポジトリ。

use choai_core::{
    Currency, FxError, FxRate, IsoDate, NewFxRate, RateKind, RateOrigin, RateRequest,
    RateSelection, parse_rates_csv,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::error::StoreError;

const SELECT_COLUMNS: &str = "rate_date, base, quote, kind, numerator, denominator, \
                              source, origin, acquired_on, verified_on";

/// 正規化 `CSV` 取込のメタデータ（`CSV` の列には含めない）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportMeta {
    /// 出所の識別子（`^[a-z0-9][a-z0-9_-]{0,31}$`）。
    pub source: String,
    /// 取得の性格。
    pub origin: RateOrigin,
    /// 取得日。
    pub acquired_on: IsoDate,
    /// 確認日（任意）。
    pub verified_on: Option<IsoDate>,
}

/// `CSV` 取込の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportSummary {
    /// 新規に挿入した行数。
    pub inserted: usize,
    /// 既存と同一内容でスキップした行数。
    pub unchanged: usize,
}

/// 1 件挿入の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InsertOutcome {
    /// 挿入した行の id。
    Inserted(i64),
    /// 同一キー・同一内容の行が既にあった。
    Unchanged,
}

struct RawRate {
    rate_date: String,
    base: String,
    quote: String,
    kind: String,
    numerator: i64,
    denominator: i64,
    source: String,
    origin: String,
    acquired_on: String,
    verified_on: Option<String>,
}

fn read_raw(row: &Row<'_>) -> rusqlite::Result<RawRate> {
    Ok(RawRate {
        rate_date: row.get(0)?,
        base: row.get(1)?,
        quote: row.get(2)?,
        kind: row.get(3)?,
        numerator: row.get(4)?,
        denominator: row.get(5)?,
        source: row.get(6)?,
        origin: row.get(7)?,
        acquired_on: row.get(8)?,
        verified_on: row.get(9)?,
    })
}

fn validate_raw(raw: RawRate) -> Result<FxRate, StoreError> {
    let base = Currency::parse_code(&raw.base)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid base currency: {}", raw.base)))?;
    let quote = Currency::parse_code(&raw.quote)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid quote currency: {}", raw.quote)))?;
    let kind = RateKind::parse(&raw.kind)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid rate kind: {}", raw.kind)))?;
    let origin = RateOrigin::parse(&raw.origin)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid rate origin: {}", raw.origin)))?;
    let rate_date =
        IsoDate::new(&raw.rate_date).map_err(|err| StoreError::InvalidData(err.to_string()))?;
    let acquired_on =
        IsoDate::new(&raw.acquired_on).map_err(|err| StoreError::InvalidData(err.to_string()))?;
    let verified_on = raw
        .verified_on
        .as_deref()
        .map(IsoDate::new)
        .transpose()
        .map_err(|err| StoreError::InvalidData(err.to_string()))?;

    Ok(FxRate::new(NewFxRate {
        rate_date,
        base,
        quote,
        kind,
        numerator: raw.numerator,
        denominator: raw.denominator,
        source: raw.source,
        origin,
        acquired_on,
        verified_on,
    })?)
}

fn conflict(rate: &FxRate) -> StoreError {
    StoreError::RateConflict {
        rate_date: rate.rate_date.as_str().to_owned(),
        kind: rate.kind.as_str().to_owned(),
        source_id: rate.source.clone(),
    }
}

fn find_existing(conn: &Connection, rate: &FxRate) -> Result<Option<FxRate>, StoreError> {
    let sql = format!(
        "SELECT {SELECT_COLUMNS} FROM fx_rates \
         WHERE rate_date = ?1 AND base = ?2 AND quote = ?3 AND kind = ?4 AND source = ?5"
    );
    let raw = conn
        .query_row(
            &sql,
            params![
                rate.rate_date.as_str(),
                rate.base.code(),
                rate.quote.code(),
                rate.kind.as_str(),
                rate.source.as_str()
            ],
            read_raw,
        )
        .optional()?;
    raw.map(validate_raw).transpose()
}

/// レートを 1 件挿入する。
///
/// 同じキー（適用日・通貨ペア・種別・出所）の既存行と全フィールドが同一なら
/// [`InsertOutcome::Unchanged`] を返す。内容が異なる場合は [`StoreError::RateConflict`]。
///
/// # Errors
///
/// 検証エラー（[`StoreError::Fx`]）、既存レートとの衝突、または `SQLite` のエラー。
pub fn insert_rate(conn: &Connection, rate: &FxRate) -> Result<InsertOutcome, StoreError> {
    if let Some(existing) = find_existing(conn, rate)? {
        return if existing == *rate {
            Ok(InsertOutcome::Unchanged)
        } else {
            Err(conflict(rate))
        };
    }
    let sql = "INSERT INTO fx_rates \
               (rate_date, base, quote, kind, numerator, denominator, \
                source, origin, acquired_on, verified_on) \
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
    let result = conn.execute(
        sql,
        params![
            rate.rate_date.as_str(),
            rate.base.code(),
            rate.quote.code(),
            rate.kind.as_str(),
            rate.numerator,
            rate.denominator,
            rate.source.as_str(),
            rate.origin.as_str(),
            rate.acquired_on.as_str(),
            rate.verified_on.as_ref().map(IsoDate::as_str)
        ],
    );
    match result {
        Ok(_) => Ok(InsertOutcome::Inserted(conn.last_insert_rowid())),
        Err(rusqlite::Error::SqliteFailure(error, _))
            if error.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            match find_existing(conn, rate)? {
                Some(existing) if existing == *rate => Ok(InsertOutcome::Unchanged),
                _ => Err(conflict(rate)),
            }
        }
        Err(err) => Err(StoreError::Sqlite(err)),
    }
}

/// 要求日以前で最も近いレートを 1 件返す。
///
/// SQL では `rate_date <= 要求日` を降順で 1 件取る。出所・種別をまたがない。
/// 休日等のフォールバック結果は `shifted` で示す。
///
/// # Errors
///
/// 該当がないときは [`StoreError::Fx`]（[`FxError::RateNotFound`]）、
/// 保存値が不正なときは [`StoreError::InvalidData`]、または `SQLite` のエラー。
pub fn lookup_rate(conn: &Connection, request: &RateRequest) -> Result<RateSelection, StoreError> {
    let sql = format!(
        "SELECT {SELECT_COLUMNS} FROM fx_rates \
         WHERE base = 'USD' AND quote = 'JPY' AND kind = ?1 AND source = ?2 AND rate_date <= ?3 \
         ORDER BY rate_date DESC LIMIT 1"
    );
    let raw = conn
        .query_row(
            &sql,
            params![
                request.kind.as_str(),
                request.source.as_str(),
                request.date.as_str()
            ],
            read_raw,
        )
        .optional()?;
    let Some(raw) = raw else {
        return Err(StoreError::Fx(FxError::RateNotFound {
            requested_date: request.date.clone(),
            kind: request.kind,
            source_id: request.source.clone(),
        }));
    };
    let rate = validate_raw(raw)?;
    let used_date = rate.rate_date.clone();
    let shifted = used_date != request.date;
    Ok(RateSelection {
        rate,
        requested_date: request.date.clone(),
        used_date,
        shifted,
    })
}

/// 正規化 `CSV` を取り込む。全体を 1 トランザクションで処理し、1 行でも失敗すれば何も残さない。
///
/// `CSV` の行から作るレートは `meta` の出所・取得種別・取得日・確認日を使う。
///
/// # Errors
///
/// `CSV` の解析・検証エラー（[`StoreError::Fx`]）、既存レートとの衝突
/// （[`StoreError::RateConflict`]）、または `SQLite` のエラー。
pub fn import_rates_csv(
    conn: &mut Connection,
    csv: &str,
    meta: &ImportMeta,
) -> Result<ImportSummary, StoreError> {
    let rows = parse_rates_csv(csv)?;
    let tx = conn.transaction()?;
    let mut summary = ImportSummary::default();
    for row in rows {
        let rate = FxRate::new(NewFxRate {
            rate_date: row.rate_date,
            base: row.base,
            quote: row.quote,
            kind: row.kind,
            numerator: row.numerator,
            denominator: row.denominator,
            source: meta.source.clone(),
            origin: meta.origin,
            acquired_on: meta.acquired_on.clone(),
            verified_on: meta.verified_on.clone(),
        })?;
        match insert_rate(&tx, &rate)? {
            InsertOutcome::Inserted(_) => summary.inserted += 1,
            InsertOutcome::Unchanged => summary.unchanged += 1,
        }
    }
    tx.commit()?;
    Ok(summary)
}

/// 保存済みのレートを一覧する（適用日昇順、次に出所・種別昇順）。
///
/// # Errors
///
/// 保存値が不正なときは [`StoreError::InvalidData`]、または `SQLite` のエラー。
pub fn list_rates(conn: &Connection) -> Result<Vec<FxRate>, StoreError> {
    let sql = format!(
        "SELECT {SELECT_COLUMNS} FROM fx_rates ORDER BY rate_date ASC, source ASC, kind ASC"
    );
    let raw_rows = {
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map([], read_raw)?;
        let mut values = Vec::new();
        for row in rows {
            values.push(row?);
        }
        values
    };
    raw_rows.into_iter().map(validate_raw).collect()
}
