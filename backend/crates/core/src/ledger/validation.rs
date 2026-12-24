use std::collections::HashSet;
use std::fmt::Write as _;

use sha2::{Digest, Sha256};

use crate::Yen;
use crate::ledger::{
    Account, JournalLine, LedgerError, NewJournal, Side, ValidatedJournal, fiscal_year_of,
};

/// 入力の内容を検証する（会計年度の存在・開閉は見ない）。
///
/// 検証: 摘要 1〜256 文字、取引先は `Some` なら 1〜128 文字、出所 1〜64 文字、
/// 明細 2 行以上、金額 > 0、科目が `accounts` に存在、借方合計 = 貸方合計。
///
/// # Errors
///
/// 文字数・行数・金額・科目・貸借一致のいずれかに違反した場合。
pub fn validate_journal(
    input: &NewJournal,
    accounts: &[Account],
) -> Result<ValidatedJournal, LedgerError> {
    validate_journal_fields(
        &input.description,
        input.counterparty.as_deref(),
        &input.source,
    )?;
    if input.lines.len() < 2 {
        return Err(LedgerError::TooFewLines(input.lines.len()));
    }
    let account_codes: HashSet<&str> = accounts.iter().map(|a| a.code.as_str()).collect();
    let mut debit = Yen::ZERO;
    let mut credit = Yen::ZERO;
    for line in &input.lines {
        if line.amount.as_i64() <= 0 {
            return Err(LedgerError::NonPositiveAmount(line.amount));
        }
        if !account_codes.contains(line.account_code.as_str()) {
            return Err(LedgerError::AccountNotFound(line.account_code.clone()));
        }
        match line.side {
            Side::Debit => {
                debit = debit
                    .checked_add(line.amount)
                    .map_err(LedgerError::Kernel)?;
            }
            Side::Credit => {
                credit = credit
                    .checked_add(line.amount)
                    .map_err(LedgerError::Kernel)?;
            }
        }
    }
    if debit != credit {
        return Err(LedgerError::Unbalanced { debit, credit });
    }
    Ok(ValidatedJournal {
        fiscal_year: fiscal_year_of(&input.date)?,
        content_hash: compute_content_hash(input),
    })
}

/// 仕訳のテキスト項目（摘要・取引先・出所）の制約を検証する。
pub(crate) fn validate_journal_fields(
    description: &str,
    counterparty: Option<&str>,
    source: &str,
) -> Result<(), LedgerError> {
    let description_len = description.chars().count();
    if !(1..=256).contains(&description_len) || description.trim().is_empty() {
        return Err(LedgerError::InvalidDescription);
    }
    if let Some(value) = counterparty {
        let len = value.chars().count();
        if !(1..=128).contains(&len) || value.trim().is_empty() {
            return Err(LedgerError::InvalidCounterparty);
        }
    }
    let source_len = source.chars().count();
    if !(1..=64).contains(&source_len) || source.trim().is_empty() {
        return Err(LedgerError::InvalidSource);
    }
    Ok(())
}

/// 正規化した入力から `content_hash`（`SHA-256` の小文字 16 進 64 文字）を計算する。
///
/// 出所（`source`）は含めない。明細は `(side, account_code, amount, tax_category)` で
/// ソートして順序に依存しないようにする。文字列はバイト長の接頭辞を付けて衝突を避ける。
#[must_use]
pub fn compute_content_hash(input: &NewJournal) -> String {
    let mut normalized = String::from("choai-journal-v1\n");
    push_field(&mut normalized, "date", input.date.as_str());
    push_field(&mut normalized, "description", &input.description);
    match &input.counterparty {
        None => normalized.push_str("counterparty=none\n"),
        Some(value) => {
            normalized.push_str("counterparty=some");
            push_len_prefixed(&mut normalized, value);
            normalized.push('\n');
        }
    }
    let _ = writeln!(normalized, "lines={}", input.lines.len());

    let mut line_encodings: Vec<String> = input.lines.iter().map(encode_line).collect();
    line_encodings.sort_unstable();
    for line in line_encodings {
        normalized.push_str(&line);
        normalized.push('\n');
    }

    let digest = Sha256::digest(normalized.as_bytes());
    let mut hash = String::with_capacity(64);
    for byte in digest {
        hash.push(char::from(HEX[usize::from(byte >> 4)]));
        hash.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hash
}

const HEX: &[u8; 16] = b"0123456789abcdef";

fn push_field(out: &mut String, name: &str, value: &str) {
    out.push_str(name);
    out.push('=');
    push_len_prefixed(out, value);
    out.push('\n');
}

fn push_len_prefixed(out: &mut String, value: &str) {
    let _ = write!(out, "{}:{value}", value.len());
}

fn encode_line(line: &JournalLine) -> String {
    format!(
        "{}\t{}\t{}\t{}",
        line.side.as_str(),
        line.account_code,
        line.amount.as_i64(),
        line.tax_category.as_str()
    )
}

#[cfg(test)]
mod tests;
