//! 銀行・カード明細 CSV の取込（プロファイル・プレビュー）。

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::ledger::compute_content_hash;
use crate::{IsoDate, NewJournal, Side, TaxCategory};

mod amount;
mod date;
mod profile;
#[cfg(test)]
mod tests;

/// 取込元の種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SourceKind {
    /// 銀行口座の明細 CSV。
    BankCsv,
    /// クレジットカードの利用明細 CSV。
    CardCsv,
}

impl SourceKind {
    /// 安定した文字列表現（DB / `serde` と同じ）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BankCsv => "bank_csv",
            Self::CardCsv => "card_csv",
        }
    }

    /// `snake_case` 表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "bank_csv" => Some(Self::BankCsv),
            "card_csv" => Some(Self::CardCsv),
            _ => None,
        }
    }
}

/// CSV の文字コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CsvEncoding {
    /// UTF-8（BOM 可）。
    Utf8,
    /// `Shift_JIS`（CP932）。
    ShiftJis,
}

/// 列の指定（ヘッダ名または `0` 始まりの列番号）。
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
#[non_exhaustive]
pub enum ColumnRef {
    /// ヘッダ行の列名（前後空白を除いて完全一致）。
    Name(String),
    /// 0 始まりの列番号。
    Index(usize),
}

/// 金額列のレイアウト。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "layout", rename_all = "snake_case")]
#[non_exhaustive]
pub enum AmountLayout {
    /// 1 列。正は基準口座の増加、負は減少。
    Signed {
        /// 金額列。
        column: ColumnRef,
    },
    /// 出金列と入金列の 2 列。出金は負、入金は正。
    WithdrawalDeposit {
        /// 出金列。
        withdrawal: ColumnRef,
        /// 入金列。
        deposit: ColumnRef,
    },
}

/// 銀行・カード CSV の列マッピングと仕訳生成の規則。DB には保存しない（V1）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImportProfile {
    /// 取込元の識別子（`^[a-z0-9][a-z0-9_-]{0,31}$`）。
    pub source: String,
    /// 取込元の種別。
    pub kind: SourceKind,
    /// 基準口座（銀行口座・カード買掛金など）の勘定科目コード（4 桁）。
    pub base_account: String,
    /// 正の金額のときに基準口座を借方（資産の増加）とするか貸方（負債の増加）とするか。
    pub base_side_for_positive: Side,
    /// 正の金額の相手勘定科目コード。
    pub positive_counter_account: String,
    /// 負の金額の相手勘定科目コード。
    pub negative_counter_account: String,
    /// 正の金額の相手勘定に付ける税区分。
    pub positive_tax_category: TaxCategory,
    /// 負の金額の相手勘定に付ける税区分。
    pub negative_tax_category: TaxCategory,
    /// 日付列。
    pub date_column: ColumnRef,
    /// 金額列のレイアウト。
    pub amount: AmountLayout,
    /// 摘要列。
    pub description_column: ColumnRef,
    /// 取引先列（任意）。
    pub counterparty_column: Option<ColumnRef>,
    /// 先頭から読み飛ばす行数（ヘッダ行を含む。`Name` 指定では最後のヘッダ行を列名に使う）。
    pub header_rows: usize,
    /// 末尾から読み飛ばす行数（合計行など）。
    pub footer_rows: usize,
}

/// 候補行の状態。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CandidateStatus {
    /// 新規に登録できる。
    New,
    /// 既存の仕訳と同じ `content_hash`。
    DuplicateExisting {
        /// 既存仕訳の ID。
        journal_id: i64,
    },
    /// このファイル内の先行する `New` 候補と同じ `content_hash`。
    DuplicateInFile,
    /// 解釈できない行。
    Invalid {
        /// 理由（複数なら `; ` 区切り）。
        message: String,
    },
}

/// プレビューの 1 行分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportCandidate {
    /// 元ファイルの 1 始まり行番号。
    pub row_number: usize,
    /// 解釈できた日付。
    pub date: Option<IsoDate>,
    /// 解釈できた符号付き金額（基準口座の増減を正負で表す前の CSV 上の符号）。
    pub amount: Option<i64>,
    /// 解釈できた摘要。
    pub description: Option<String>,
    /// 解釈できた取引先。
    pub counterparty: Option<String>,
    /// 登録候補（不正行は `None`）。
    pub journal: Option<NewJournal>,
    /// 候補の `content_hash`。
    pub content_hash: Option<String>,
    /// 状態。
    pub status: CandidateStatus,
}

/// プレビューの件数内訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportSummary {
    /// 新規に登録できる行数。
    pub new: usize,
    /// 既存仕訳と重複する行数。
    pub duplicate_existing: usize,
    /// ファイル内で重複する行数。
    pub duplicate_in_file: usize,
    /// 解釈できない行数。
    pub invalid: usize,
}

/// プレビュー結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPreview {
    /// 取込元の識別子。
    pub source: String,
    /// 取込元の種別。
    pub kind: SourceKind,
    /// 元ファイル名。
    pub file_name: Option<String>,
    /// 元バイト列の `SHA-256`（小文字 16 進 64 文字）。
    pub file_sha256: String,
    /// 判定した文字コード。
    pub encoding: CsvEncoding,
    /// データ行数（ヘッダ・フッタ・空行と、出金入金とも 0 の行を除く）。
    pub rows_total: usize,
    /// 行ごとの候補。
    pub candidates: Vec<ImportCandidate>,
    /// 件数内訳。
    pub summary: ImportSummary,
}

/// 不正行の詳細。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImportRowError {
    /// 元ファイルの 1 始まり行番号。
    pub row_number: usize,
    /// 理由。
    pub message: String,
}

/// `imports` のエラー。
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ImportsError {
    /// `source` の形式が不正。
    #[error("取込元の識別子が不正です: {0}")]
    InvalidSource(String),
    /// 勘定科目コードの形式が不正。
    #[error("勘定科目コードが不正です: {0}")]
    InvalidAccount(String),
    /// 基準口座と相手勘定が同一。
    #[error("基準口座と相手勘定が同一です: {0}")]
    SameAccount(String),
    /// プロファイルの設定が不正（列が見つからない等）。
    #[error("プロファイルが不正です: {0}")]
    InvalidProfile(String),
    /// ファイル名が不正（空または 256 文字超）。
    #[error("ファイル名が不正です: {0}")]
    InvalidFileName(String),
    /// 文字コードを判定できない。
    #[error("文字コードを判定できません: {0}")]
    Encoding(String),
    /// CSV として読めない（行数設定を含む）。
    #[error("CSV を読めません: {0}")]
    InvalidCsv(String),
}

/// CSV のバイト列から仕訳候補をプレビューする（I/O なし）。
///
/// `existing` は既存仕訳の `content_hash` → `journal_id`。ファイルの再取込チェックと登録は
/// 呼び出し側（store）が行う。
///
/// # Errors
///
/// `file_name` が不正、プロファイルが不正、文字コードが判定できない、CSV として読めない場合。
pub fn preview_csv<S: std::hash::BuildHasher>(
    profile: &CsvImportProfile,
    file_name: Option<&str>,
    bytes: &[u8],
    existing: &HashMap<String, i64, S>,
) -> Result<ImportPreview, ImportsError> {
    validate_file_name(file_name)?;
    profile::validate(profile)?;
    let file_sha256 = sha256_hex(bytes);
    let (text, encoding) = decode(bytes)?;
    let records = read_records(&text)?;
    let skip = profile
        .header_rows
        .checked_add(profile.footer_rows)
        .ok_or_else(|| ImportsError::InvalidCsv("ヘッダ・フッタの行数が大きすぎます".to_owned()))?;
    if skip > records.len() {
        return Err(ImportsError::InvalidCsv(format!(
            "ヘッダ・フッタの行数（{skip}）が CSV の行数（{}）を超えています",
            records.len()
        )));
    }
    let header = if profile.header_rows > 0 {
        Some(&records[profile.header_rows - 1].1)
    } else {
        None
    };
    let columns = profile::resolve(profile, header)?;
    let column_check = match header {
        Some(header) => ColumnCheck::Exact(header.len()),
        None => ColumnCheck::AtLeast(columns.max_index + 1),
    };
    let data_end = records.len() - profile.footer_rows;
    let candidates = build_candidates(
        profile,
        &columns,
        &records[profile.header_rows..data_end],
        column_check,
        existing,
    );
    let mut summary = ImportSummary::default();
    for candidate in &candidates {
        match candidate.status {
            CandidateStatus::New => summary.new += 1,
            CandidateStatus::DuplicateExisting { .. } => summary.duplicate_existing += 1,
            CandidateStatus::DuplicateInFile => summary.duplicate_in_file += 1,
            CandidateStatus::Invalid { .. } => summary.invalid += 1,
        }
    }
    Ok(ImportPreview {
        source: profile.source.clone(),
        kind: profile.kind,
        file_name: file_name.map(str::to_owned),
        file_sha256,
        encoding,
        rows_total: candidates.len(),
        candidates,
        summary,
    })
}

fn read_records(text: &str) -> Result<Vec<(usize, csv::StringRecord)>, ImportsError> {
    let mut records = Vec::new();
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    for (index, record) in reader.records().enumerate() {
        let record = record
            .map_err(|err| ImportsError::InvalidCsv(format!("{} 行目付近: {err}", index + 1)))?;
        let line = record
            .position()
            .and_then(|position| usize::try_from(position.byte()).ok())
            .and_then(|byte| {
                let bytes = text.as_bytes();
                bytes.get(..=byte).or_else(|| bytes.get(..byte))
            })
            .map_or(index + 1, |prefix| {
                prefix.split(|byte| *byte == b'\n').count()
            });
        records.push((line, record));
    }
    Ok(records)
}

#[derive(Clone, Copy)]
enum ColumnCheck {
    Exact(usize),
    AtLeast(usize),
}

fn build_candidates<S: std::hash::BuildHasher>(
    profile: &CsvImportProfile,
    columns: &profile::ResolvedColumns,
    data: &[(usize, csv::StringRecord)],
    column_check: ColumnCheck,
    existing: &HashMap<String, i64, S>,
) -> Vec<ImportCandidate> {
    let mut seen_new: HashSet<String> = HashSet::new();
    let mut candidates = Vec::new();
    for (row_number, record) in data {
        if record.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let expected_columns = match column_check {
            ColumnCheck::Exact(expected) => (record.len() != expected).then_some(expected),
            ColumnCheck::AtLeast(expected) => (record.len() < expected).then_some(expected),
        };
        if let Some(expected_columns) = expected_columns {
            candidates.push(ImportCandidate {
                row_number: *row_number,
                date: None,
                amount: None,
                description: None,
                counterparty: None,
                journal: None,
                content_hash: None,
                status: CandidateStatus::Invalid {
                    message: format!(
                        "列数が一致しません（期待値 {expected_columns}、実際 {}）",
                        record.len()
                    ),
                },
            });
            continue;
        }
        match profile::build_row(profile, columns, record) {
            profile::RowOutcome::Skip => {}
            profile::RowOutcome::Invalid {
                date,
                amount,
                description,
                counterparty,
                message,
            } => candidates.push(ImportCandidate {
                row_number: *row_number,
                date,
                amount,
                description,
                counterparty,
                journal: None,
                content_hash: None,
                status: CandidateStatus::Invalid { message },
            }),
            profile::RowOutcome::Valid(row) => {
                let hash = compute_content_hash(&row.journal);
                let status = if let Some(journal_id) = existing.get(&hash) {
                    CandidateStatus::DuplicateExisting {
                        journal_id: *journal_id,
                    }
                } else if seen_new.insert(hash.clone()) {
                    CandidateStatus::New
                } else {
                    CandidateStatus::DuplicateInFile
                };
                candidates.push(ImportCandidate {
                    row_number: *row_number,
                    date: Some(row.date),
                    amount: Some(row.amount),
                    description: Some(row.description),
                    counterparty: row.counterparty,
                    journal: Some(row.journal),
                    content_hash: Some(hash),
                    status,
                });
            }
        }
    }
    candidates
}

fn validate_file_name(file_name: Option<&str>) -> Result<(), ImportsError> {
    let Some(name) = file_name else {
        return Ok(());
    };
    let len = name.chars().count();
    if !(1..=256).contains(&len) || name.trim().is_empty() {
        return Err(ImportsError::InvalidFileName(name.to_owned()));
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut hash = String::with_capacity(64);
    for byte in digest {
        hash.push(char::from(HEX[usize::from(byte >> 4)]));
        hash.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hash
}

fn decode(bytes: &[u8]) -> Result<(String, CsvEncoding), ImportsError> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(ImportsError::Encoding(
            "UTF-16 は未対応です（UTF-8 または Shift_JIS）".to_owned(),
        ));
    }
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        let text = std::str::from_utf8(rest)
            .map_err(|err| ImportsError::Encoding(format!("UTF-8 (BOM): {err}")))?;
        return Ok((text.to_owned(), CsvEncoding::Utf8));
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok((text.to_owned(), CsvEncoding::Utf8));
    }
    let (decoded, _, had_errors) = encoding_rs::SHIFT_JIS.decode(bytes);
    if had_errors {
        return Err(ImportsError::Encoding(
            "UTF-8 でも Shift_JIS (CP932) でもありません".to_owned(),
        ));
    }
    Ok((decoded.into_owned(), CsvEncoding::ShiftJis))
}

/// プレビュー結果の不正行を [`ImportRowError`] 一覧にする。
#[must_use]
pub fn invalid_rows(preview: &ImportPreview) -> Vec<ImportRowError> {
    preview
        .candidates
        .iter()
        .filter_map(|candidate| match &candidate.status {
            CandidateStatus::Invalid { message } => Some(ImportRowError {
                row_number: candidate.row_number,
                message: message.clone(),
            }),
            _ => None,
        })
        .collect()
}

/// 金額文字列を解析する（テスト・後続の CLI 用）。
///
/// # Errors
///
/// 空欄、解釈できない文字、オーバーフローなど。
pub fn parse_yen_amount(raw: &str) -> Result<i64, String> {
    amount::parse_amount(raw)
}

/// 日付文字列を解析する（テスト・後続の CLI 用）。
///
/// # Errors
///
/// 対応形式外・暦として不正など。
pub fn parse_csv_date(raw: &str) -> Result<IsoDate, String> {
    date::parse_csv_date(raw)
}
