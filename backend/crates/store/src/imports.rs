//! 銀行・カード CSV のプレビューと取込（`import_sources` 履歴）。

use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Transaction, params};

use choai_core::{
    CandidateStatus, CsvImportProfile, ImportPreview, SourceKind, invalid_rows, preview_csv,
};

use crate::error::StoreError;

/// 取込履歴の 1 行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSourceRecord {
    /// 履歴 ID。
    pub id: i64,
    /// 取込元の識別子。
    pub source: String,
    /// 取込元の種別。
    pub kind: SourceKind,
    /// 元ファイル名。
    pub file_name: Option<String>,
    /// 元バイト列の `SHA-256`。
    pub file_sha256: String,
    /// 取り込んだ日時（UTC、ISO 8601）。
    pub imported_at: String,
    /// 対象データ行数。
    pub rows_total: i64,
    /// 登録した仕訳数。
    pub rows_imported: i64,
    /// 重複でスキップした行数。
    pub rows_duplicate: i64,
}

/// `apply_csv_import` の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportApplyResult {
    /// `import_sources` の ID。
    pub import_id: i64,
    /// 実行時のプレビュー。
    pub preview: ImportPreview,
    /// 登録した仕訳の ID（候補順）。
    pub journal_ids: Vec<i64>,
    /// 登録した仕訳数。
    pub rows_imported: usize,
    /// 重複でスキップした行数。
    pub rows_duplicate: usize,
}

fn load_existing(conn: &Connection) -> Result<HashMap<String, i64>, StoreError> {
    let mut stmt = conn.prepare("SELECT id, content_hash FROM journals")?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut map = HashMap::new();
    for row in rows {
        let (id, hash) = row?;
        map.insert(hash, id);
    }
    Ok(map)
}

fn imported_id(conn: &Connection, sha256: &str) -> Result<Option<i64>, StoreError> {
    conn.query_row(
        "SELECT id FROM import_sources WHERE file_sha256 = ?1",
        [sha256],
        |row| row.get(0),
    )
    .optional()
    .map_err(StoreError::from)
}

pub(crate) fn preview_csv_import(
    conn: &Connection,
    profile: &CsvImportProfile,
    file_name: Option<&str>,
    bytes: &[u8],
) -> Result<ImportPreview, StoreError> {
    let existing = load_existing(conn)?;
    let preview = preview_csv(profile, file_name, bytes, &existing)?;
    if let Some(id) = imported_id(conn, &preview.file_sha256)? {
        return Err(StoreError::ImportAlreadyImported(format!(
            "{} (import {id})",
            preview.file_sha256
        )));
    }
    Ok(preview)
}

pub(crate) fn apply_csv_import(
    tx: &Transaction<'_>,
    profile: &CsvImportProfile,
    file_name: Option<&str>,
    bytes: &[u8],
) -> Result<ImportApplyResult, StoreError> {
    let preview = preview_csv_import(tx, profile, file_name, bytes)?;
    let invalid = invalid_rows(&preview);
    if !invalid.is_empty() {
        return Err(StoreError::ImportHasInvalidRows(invalid));
    }
    let mut journal_ids = Vec::new();
    for candidate in &preview.candidates {
        if candidate.status == CandidateStatus::New {
            let journal = candidate.journal.as_ref().ok_or_else(|| {
                StoreError::InvalidData(format!(
                    "New 候補に行 {} の仕訳がありません",
                    candidate.row_number
                ))
            })?;
            let saved = crate::ledger::insert_journal_tx(tx, journal)?;
            journal_ids.push(saved.id);
        }
    }
    let rows_imported = journal_ids.len();
    let rows_duplicate = preview.summary.duplicate_existing + preview.summary.duplicate_in_file;
    let rows_total = preview.rows_total;
    let to_i64 = |value: usize| -> Result<i64, StoreError> {
        i64::try_from(value)
            .map_err(|_| StoreError::InvalidData(format!("件数が範囲外です: {value}")))
    };
    tx.execute(
        "INSERT INTO import_sources
           (source, kind, file_name, file_sha256, rows_total, rows_imported, rows_duplicate)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            profile.source,
            profile.kind.as_str(),
            file_name,
            preview.file_sha256,
            to_i64(rows_total)?,
            to_i64(rows_imported)?,
            to_i64(rows_duplicate)?,
        ],
    )?;
    let import_id = tx.last_insert_rowid();
    Ok(ImportApplyResult {
        import_id,
        preview,
        journal_ids,
        rows_imported,
        rows_duplicate,
    })
}

type SourceRow = (
    i64,
    String,
    String,
    Option<String>,
    String,
    String,
    i64,
    i64,
    i64,
);

fn source_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SourceRow> {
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
    ))
}

fn validate_source_row(row: SourceRow) -> Result<ImportSourceRecord, StoreError> {
    let (
        id,
        source,
        kind,
        file_name,
        file_sha256,
        imported_at,
        rows_total,
        rows_imported,
        rows_duplicate,
    ) = row;
    let kind = SourceKind::parse(&kind)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid source kind: {kind}")))?;
    Ok(ImportSourceRecord {
        id,
        source,
        kind,
        file_name,
        file_sha256,
        imported_at,
        rows_total,
        rows_imported,
        rows_duplicate,
    })
}

pub(crate) fn list_import_sources(
    conn: &Connection,
) -> Result<Vec<ImportSourceRecord>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, source, kind, file_name, file_sha256, imported_at,
                rows_total, rows_imported, rows_duplicate
         FROM import_sources ORDER BY id",
    )?;
    let rows = stmt.query_map([], source_from_row)?;
    let mut records = Vec::new();
    for row in rows {
        records.push(validate_source_row(row?)?);
    }
    Ok(records)
}

pub(crate) fn get_import_source(
    conn: &Connection,
    id: i64,
) -> Result<Option<ImportSourceRecord>, StoreError> {
    let row = conn
        .query_row(
            "SELECT id, source, kind, file_name, file_sha256, imported_at,
                    rows_total, rows_imported, rows_duplicate
             FROM import_sources WHERE id = ?1",
            [id],
            source_from_row,
        )
        .optional()?;
    row.map(validate_source_row).transpose()
}
