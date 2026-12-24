use std::collections::BTreeMap;

use rusqlite::types::ValueRef;
use rusqlite::{Connection, params};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

use crate::error::StoreError;

/// エクスポートするセル値（`SQLite` の `INTEGER` / `TEXT` / `NULL` のみ）。
enum Cell {
    Null,
    Integer(i64),
    Text(String),
}

impl Serialize for Cell {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Null => serializer.serialize_unit(),
            Self::Integer(number) => serializer.serialize_i64(*number),
            Self::Text(text) => serializer.serialize_str(text),
        }
    }
}

/// テーブル 1 つ分のエクスポート。列定義順で行を `JSON` 化する。
struct TableExport {
    columns: Vec<String>,
    rows: Vec<Vec<Cell>>,
}

impl Serialize for TableExport {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut seq = serializer.serialize_seq(Some(self.rows.len()))?;
        for row in &self.rows {
            seq.serialize_element(&RowView {
                columns: &self.columns,
                values: row,
            })?;
        }
        seq.end()
    }
}

struct RowView<'a> {
    columns: &'a [String],
    values: &'a [Cell],
}

impl Serialize for RowView<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.columns.len()))?;
        for (column, value) in self.columns.iter().zip(self.values) {
            map.serialize_entry(column, value)?;
        }
        map.end()
    }
}

struct ExportDoc {
    schema_version: u32,
    tables: BTreeMap<String, TableExport>,
}

impl Serialize for ExportDoc {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("schema_version", &self.schema_version)?;
        map.serialize_entry("tables", &self.tables)?;
        map.end()
    }
}

/// 全テーブルを `JSON` 文字列にエクスポートする。
///
/// 形式は `{ "schema_version": N, "tables": { name: [ { column: value } ] } }`。
/// テーブル名は昇順、行内の列は `PRAGMA table_info` の定義順。
///
/// # Errors
///
/// クエリに失敗、`REAL` / BLOB が含まれる、または `JSON` 化に失敗した場合。
pub(crate) fn export_json(conn: &Connection) -> Result<String, StoreError> {
    let schema_version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let schema_version = u32::try_from(schema_version).map_err(|_| {
        StoreError::InvalidData(format!("invalid schema version: {schema_version}"))
    })?;

    let mut tables = BTreeMap::new();
    for table in table_names(conn)? {
        let columns = table_columns(conn, &table)?;
        let rows = read_rows(conn, &table, &columns)?;
        tables.insert(table, TableExport { columns, rows });
    }

    serde_json::to_string(&ExportDoc {
        schema_version,
        tables,
    })
    .map_err(|err| StoreError::InvalidData(err.to_string()))
}

/// 1 テーブルを RFC 4180 準拠の `CSV` 文字列にする（ヘッダ行つき、`\n` 改行）。
///
/// # Errors
///
/// テーブル名が不正・存在しない、クエリに失敗、または `REAL` / BLOB が含まれる場合。
pub(crate) fn export_table_csv(conn: &Connection, table: &str) -> Result<String, StoreError> {
    validate_table_name(table)?;
    if !table_names(conn)?.iter().any(|name| name == table) {
        return Err(StoreError::UnknownTable(table.to_owned()));
    }
    let columns = table_columns(conn, table)?;
    let rows = read_rows(conn, table, &columns)?;

    let mut out = String::new();
    for (index, column) in columns.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        push_csv_cell(&mut out, column);
    }
    out.push('\n');
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            match cell {
                Cell::Null => {}
                Cell::Integer(number) => out.push_str(&number.to_string()),
                Cell::Text(text) => push_csv_cell(&mut out, text),
            }
        }
        out.push('\n');
    }
    Ok(out)
}

fn validate_table_name(table: &str) -> Result<(), StoreError> {
    if table.is_empty() || table.contains('\0') {
        return Err(StoreError::InvalidTableName(table.to_owned()));
    }
    Ok(())
}

fn table_names(conn: &Connection) -> Result<Vec<String>, StoreError> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master \
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name ASC",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut names = Vec::new();
    for row in rows {
        names.push(row?);
    }
    names.sort();
    Ok(names)
}

fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, StoreError> {
    let mut stmt = conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid ASC")?;
    let rows = stmt.query_map(params![table], |row| row.get::<_, String>(0))?;
    let mut columns = Vec::new();
    for row in rows {
        columns.push(row?);
    }
    Ok(columns)
}

fn read_rows(
    conn: &Connection,
    table: &str,
    columns: &[String],
) -> Result<Vec<Vec<Cell>>, StoreError> {
    let sql = format!("SELECT * FROM {} ORDER BY rowid ASC", quote_ident(table));
    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query([])?;
    let mut result = Vec::new();
    while let Some(row) = rows.next()? {
        let mut values = Vec::with_capacity(columns.len());
        for (index, column) in columns.iter().enumerate() {
            values.push(cell_value(row.get_ref(index)?, table, column)?);
        }
        result.push(values);
    }
    Ok(result)
}

fn cell_value(value: ValueRef<'_>, table: &str, column: &str) -> Result<Cell, StoreError> {
    match value {
        ValueRef::Null => Ok(Cell::Null),
        ValueRef::Integer(number) => Ok(Cell::Integer(number)),
        ValueRef::Text(bytes) => {
            let text = std::str::from_utf8(bytes)
                .map_err(|err| StoreError::InvalidData(err.to_string()))?;
            Ok(Cell::Text(text.to_owned()))
        }
        // NOTE: V1 に REAL / BLOB 列はない。混入したら失敗させる（N-01）。
        ValueRef::Real(_) => Err(StoreError::UnsupportedValue {
            table: table.to_owned(),
            column: column.to_owned(),
            kind: "REAL".to_owned(),
        }),
        ValueRef::Blob(_) => Err(StoreError::UnsupportedValue {
            table: table.to_owned(),
            column: column.to_owned(),
            kind: "BLOB".to_owned(),
        }),
    }
}

fn quote_ident(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    out.push('"');
    for ch in name.chars() {
        if ch == '"' {
            out.push('"');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

fn push_csv_cell(out: &mut String, cell: &str) {
    if cell.contains([',', '"', '\n', '\r']) {
        out.push('"');
        for ch in cell.chars() {
            if ch == '"' {
                out.push('"');
            }
            out.push(ch);
        }
        out.push('"');
    } else {
        out.push_str(cell);
    }
}
