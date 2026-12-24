use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

use choai_core::{
    IsoDate, Journal, JournalLine, NewJournal, Side, TaxCategory, TaxYear, Yen, fiscal_year_of,
    validate_journal,
};

use crate::audit::{AuditAction, NewAuditEntry, append_journal_audit};
use crate::error::StoreError;
use crate::ledger::fiscal_years;
use crate::ledger::parse_tax_year;

fn parse_side(value: &str) -> Result<Side, StoreError> {
    Side::parse(value).ok_or_else(|| StoreError::InvalidData(format!("invalid side: {value}")))
}

fn parse_tax_category(value: &str) -> Result<TaxCategory, StoreError> {
    TaxCategory::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid tax category: {value}")))
}

fn parse_date(value: &str) -> Result<IsoDate, StoreError> {
    IsoDate::new(value).map_err(|err| StoreError::InvalidData(err.to_string()))
}

type HeaderRow = (i64, i64, String, String, Option<String>, String, String);

fn header_from_row(row: &rusqlite::Row<'_>) -> Result<HeaderRow, rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
    ))
}

fn journal_from_header(header: HeaderRow, lines: Vec<JournalLine>) -> Result<Journal, StoreError> {
    let (id, fiscal_year, date, description, counterparty, source, content_hash) = header;
    Ok(Journal {
        id,
        fiscal_year: parse_tax_year(fiscal_year)?,
        date: parse_date(&date)?,
        description,
        counterparty,
        source,
        content_hash,
        lines,
    })
}

fn load_lines(conn: &Connection, journal_id: i64) -> Result<Vec<JournalLine>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT side, account_code, amount, tax_category
         FROM journal_lines WHERE journal_id = ?1 ORDER BY line_no",
    )?;
    let rows = stmt.query_map([journal_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    let mut lines = Vec::new();
    for row in rows {
        let (side, account_code, amount, tax_category) = row?;
        lines.push(JournalLine {
            side: parse_side(&side)?,
            account_code,
            amount: Yen::new(amount),
            tax_category: parse_tax_category(&tax_category)?,
        });
    }
    Ok(lines)
}

const HEADER_SELECT: &str =
    "SELECT id, fiscal_year, journal_date, description, counterparty, source, content_hash
     FROM journals";

/// 仕訳を 1 件取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_journal(conn: &Connection, id: i64) -> Result<Option<Journal>, StoreError> {
    let header = conn
        .query_row(
            &format!("{HEADER_SELECT} WHERE id = ?1"),
            [id],
            header_from_row,
        )
        .optional()?;
    match header {
        Some(header) => {
            let lines = load_lines(conn, id)?;
            Ok(Some(journal_from_header(header, lines)?))
        }
        None => Ok(None),
    }
}

fn assemble_journals(
    headers: Vec<HeaderRow>,
    mut lines_by_journal: HashMap<i64, Vec<JournalLine>>,
) -> Result<Vec<Journal>, StoreError> {
    let mut journals = Vec::with_capacity(headers.len());
    for header in headers {
        let lines = lines_by_journal.remove(&header.0).unwrap_or_default();
        journals.push(journal_from_header(header, lines)?);
    }
    Ok(journals)
}

fn load_lines_map(
    conn: &Connection,
    param: Option<i32>,
) -> Result<HashMap<i64, Vec<JournalLine>>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT l.journal_id, l.side, l.account_code, l.amount, l.tax_category
         FROM journal_lines l JOIN journals j ON j.id = l.journal_id
         WHERE (?1 IS NULL OR j.fiscal_year = ?1)
         ORDER BY l.journal_id, l.line_no",
    )?;
    let rows = stmt.query_map([param], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;
    let mut map: HashMap<i64, Vec<JournalLine>> = HashMap::new();
    for row in rows {
        let (journal_id, side, account_code, amount, tax_category) = row?;
        map.entry(journal_id).or_default().push(JournalLine {
            side: parse_side(&side)?,
            account_code,
            amount: Yen::new(amount),
            tax_category: parse_tax_category(&tax_category)?,
        });
    }
    Ok(map)
}

fn load_headers(conn: &Connection, param: Option<i32>) -> Result<Vec<HeaderRow>, StoreError> {
    let sql = format!(
        "{HEADER_SELECT} WHERE (?1 IS NULL OR fiscal_year = ?1)
         ORDER BY fiscal_year, journal_date, id"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map([param], header_from_row)?;
    let mut headers = Vec::new();
    for row in rows {
        headers.push(row?);
    }
    Ok(headers)
}

/// 指定年度の仕訳を日付昇順・ID 昇順で返す。
///
/// # Errors
///
/// 会計年度が存在しない場合は [`StoreError::FiscalYearNotFound`]、保存値が不正な場合は
/// [`StoreError::InvalidData`]。
pub fn list_journals(conn: &Connection, year: TaxYear) -> Result<Vec<Journal>, StoreError> {
    fiscal_years::ensure_exists(conn, year)?;
    let headers = load_headers(conn, Some(year.year()))?;
    let lines = load_lines_map(conn, Some(year.year()))?;
    assemble_journals(headers, lines)
}

pub(crate) fn list_all_journals(conn: &Connection) -> Result<Vec<Journal>, StoreError> {
    let headers = load_headers(conn, None)?;
    let lines = load_lines_map(conn, None)?;
    assemble_journals(headers, lines)
}

fn insert_lines(
    tx: &rusqlite::Transaction<'_>,
    journal_id: i64,
    lines: &[JournalLine],
) -> Result<(), StoreError> {
    let mut stmt = tx.prepare(
        "INSERT INTO journal_lines (journal_id, line_no, side, account_code, amount, tax_category)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (index, line) in lines.iter().enumerate() {
        let line_no = i64::try_from(index + 1)
            .map_err(|_| StoreError::InvalidData("too many journal lines".to_owned()))?;
        stmt.execute(rusqlite::params![
            journal_id,
            line_no,
            line.side.as_str(),
            line.account_code,
            line.amount.as_i64(),
            line.tax_category.as_str()
        ])?;
    }
    Ok(())
}

fn find_hash_conflict(
    conn: &Connection,
    content_hash: &str,
    exclude_id: Option<i64>,
) -> Result<Option<i64>, StoreError> {
    let conflict = match exclude_id {
        Some(id) => conn
            .query_row(
                "SELECT id FROM journals WHERE content_hash = ?1 AND id != ?2",
                rusqlite::params![content_hash, id],
                |row| row.get::<_, i64>(0),
            )
            .optional()?,
        None => conn
            .query_row(
                "SELECT id FROM journals WHERE content_hash = ?1",
                [content_hash],
                |row| row.get::<_, i64>(0),
            )
            .optional()?,
    };
    Ok(conflict)
}

fn insert_header(
    tx: &rusqlite::Transaction<'_>,
    input: &NewJournal,
    fiscal_year: TaxYear,
    content_hash: &str,
) -> Result<i64, StoreError> {
    tx.execute(
        "INSERT INTO journals
           (fiscal_year, journal_date, description, counterparty, source, content_hash)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            fiscal_year.year(),
            input.date.as_str(),
            input.description,
            input.counterparty.as_deref(),
            input.source,
            content_hash
        ],
    )?;
    Ok(tx.last_insert_rowid())
}

/// 既存トランザクション内で仕訳を作成する（呼び出し側が commit / rollback する）。
///
/// # Errors
///
/// 会計年度が無い・閉じている、検証失敗、`content_hash` の重複、`SQLite` エラー。
pub(crate) fn insert_journal_tx(
    tx: &rusqlite::Transaction<'_>,
    input: &NewJournal,
) -> Result<Journal, StoreError> {
    let fiscal_year = fiscal_year_of(&input.date)?;
    fiscal_years::ensure_open(tx, fiscal_year)?;
    let accounts = crate::ledger::list_accounts(tx)?;
    let validated = validate_journal(input, &accounts)?;
    if let Some(existing) = find_hash_conflict(tx, &validated.content_hash, None)? {
        return Err(StoreError::DuplicateContentHash(format!(
            "{} (journal {existing})",
            validated.content_hash
        )));
    }
    let id = insert_header(tx, input, fiscal_year, &validated.content_hash)?;
    insert_lines(tx, id, &input.lines)?;
    Ok(Journal {
        id,
        fiscal_year,
        date: input.date.clone(),
        description: input.description.clone(),
        counterparty: input.counterparty.clone(),
        source: input.source.clone(),
        content_hash: validated.content_hash,
        lines: input.lines.clone(),
    })
}

/// 仕訳を作成する。会計年度は日付の暦年から導出し、`open` であることを要求する。
///
/// # Errors
///
/// 会計年度が無い・閉じている、検証失敗、`content_hash` の重複、`SQLite` エラー。
pub fn create_journal(conn: &mut Connection, input: &NewJournal) -> Result<Journal, StoreError> {
    let tx = conn.transaction()?;
    let journal = insert_journal_tx(&tx, input)?;
    tx.commit()?;
    Ok(journal)
}

fn audit_value(journal: &Journal) -> Result<Value, StoreError> {
    serde_json::to_value(journal).map_err(|err| StoreError::InvalidData(err.to_string()))
}

/// 仕訳を更新する。変更前後を監査ログに同一トランザクションで追記する。
///
/// # Errors
///
/// 仕訳が無い、会計年度が閉じている、検証失敗、`content_hash` の重複、`SQLite` エラー。
pub fn update_journal(
    conn: &mut Connection,
    id: i64,
    input: &NewJournal,
    reason: Option<&str>,
) -> Result<Journal, StoreError> {
    let tx = conn.transaction()?;
    let existing = get_journal(&tx, id)?.ok_or(StoreError::JournalNotFound(id))?;
    fiscal_years::ensure_open(&tx, existing.fiscal_year)?;
    let accounts = crate::ledger::list_accounts(&tx)?;
    let validated = validate_journal(input, &accounts)?;
    fiscal_years::ensure_open(&tx, validated.fiscal_year)?;
    if let Some(conflict) = find_hash_conflict(&tx, &validated.content_hash, Some(id))? {
        return Err(StoreError::DuplicateContentHash(format!(
            "{} (journal {conflict})",
            validated.content_hash
        )));
    }
    let updated = Journal {
        id,
        fiscal_year: validated.fiscal_year,
        date: input.date.clone(),
        description: input.description.clone(),
        counterparty: input.counterparty.clone(),
        source: input.source.clone(),
        content_hash: validated.content_hash,
        lines: input.lines.clone(),
    };
    let before = audit_value(&existing)?;
    let after = audit_value(&updated)?;
    append_journal_audit(
        &tx,
        id,
        &NewAuditEntry {
            action: AuditAction::Update,
            before,
            after,
            reason: reason.map(str::to_owned),
        },
    )?;
    tx.execute(
        "UPDATE journals SET
           fiscal_year = ?1, journal_date = ?2, description = ?3, counterparty = ?4,
           source = ?5, content_hash = ?6,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?7",
        rusqlite::params![
            validated.fiscal_year.year(),
            input.date.as_str(),
            input.description,
            input.counterparty.as_deref(),
            input.source,
            updated.content_hash,
            id
        ],
    )?;
    tx.execute("DELETE FROM journal_lines WHERE journal_id = ?1", [id])?;
    insert_lines(&tx, id, &input.lines)?;
    tx.commit()?;
    Ok(updated)
}

/// 仕訳を削除する。削除前の内容を監査ログに同一トランザクションで追記する。
///
/// # Errors
///
/// 仕訳が無い、会計年度が閉じている、`SQLite` エラー。
pub fn delete_journal(
    conn: &mut Connection,
    id: i64,
    reason: Option<&str>,
) -> Result<(), StoreError> {
    let tx = conn.transaction()?;
    let existing = get_journal(&tx, id)?.ok_or(StoreError::JournalNotFound(id))?;
    fiscal_years::ensure_open(&tx, existing.fiscal_year)?;
    let before = audit_value(&existing)?;
    append_journal_audit(
        &tx,
        id,
        &NewAuditEntry {
            action: AuditAction::Delete,
            before,
            after: Value::Null,
            reason: reason.map(str::to_owned),
        },
    )?;
    tx.execute("DELETE FROM journals WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}
