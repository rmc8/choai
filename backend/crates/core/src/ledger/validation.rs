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
mod tests {
    use super::*;
    use crate::IsoDate;
    use crate::ledger::AccountCategory;
    use crate::ledger::TaxCategory;

    fn accounts() -> Vec<Account> {
        vec![
            Account::new("1001", "現金", AccountCategory::Asset).unwrap(),
            Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
        ]
    }

    fn input() -> NewJournal {
        NewJournal {
            date: IsoDate::new("2025-03-15").unwrap(),
            description: "売上入金".to_owned(),
            counterparty: Some("株式会社A".to_owned()),
            source: "manual".to_owned(),
            lines: vec![
                JournalLine {
                    side: Side::Debit,
                    account_code: "1001".to_owned(),
                    amount: Yen::new(110_000),
                    tax_category: TaxCategory::OutOfScope,
                },
                JournalLine {
                    side: Side::Credit,
                    account_code: "4001".to_owned(),
                    amount: Yen::new(110_000),
                    tax_category: TaxCategory::TaxableSale10,
                },
            ],
        }
    }

    #[test]
    fn accepts_valid_journal() {
        let validated = validate_journal(&input(), &accounts()).unwrap();
        assert_eq!(validated.fiscal_year.year(), 2025);
        assert_eq!(validated.content_hash.len(), 64);
    }

    #[test]
    fn rejects_unbalanced() {
        let mut bad = input();
        bad.lines[0].amount = Yen::new(100_000);
        assert!(matches!(
            validate_journal(&bad, &accounts()),
            Err(LedgerError::Unbalanced { .. })
        ));
    }

    #[test]
    fn rejects_too_few_lines() {
        let mut bad = input();
        bad.lines.truncate(1);
        assert!(matches!(
            validate_journal(&bad, &accounts()),
            Err(LedgerError::TooFewLines(1))
        ));
    }

    #[test]
    fn rejects_non_positive_and_unknown_account() {
        let mut zero = input();
        zero.lines[0].amount = Yen::ZERO;
        assert!(matches!(
            validate_journal(&zero, &accounts()),
            Err(LedgerError::NonPositiveAmount(_))
        ));

        let mut unknown = input();
        unknown.lines[0].account_code = "9999".to_owned();
        assert!(matches!(
            validate_journal(&unknown, &accounts()),
            Err(LedgerError::AccountNotFound(_))
        ));
    }

    #[test]
    fn rejects_invalid_fields() {
        let mut empty_description = input();
        empty_description.description = "   ".to_owned();
        assert!(matches!(
            validate_journal(&empty_description, &accounts()),
            Err(LedgerError::InvalidDescription)
        ));

        let mut empty_counterparty = input();
        empty_counterparty.counterparty = Some(String::new());
        assert!(matches!(
            validate_journal(&empty_counterparty, &accounts()),
            Err(LedgerError::InvalidCounterparty)
        ));

        let mut empty_source = input();
        empty_source.source = String::new();
        assert!(matches!(
            validate_journal(&empty_source, &accounts()),
            Err(LedgerError::InvalidSource)
        ));
    }

    #[test]
    fn hash_is_order_independent_for_lines() {
        let original = input();
        let mut swapped = input();
        swapped.lines.reverse();
        assert_eq!(
            compute_content_hash(&original),
            compute_content_hash(&swapped)
        );
    }

    #[test]
    fn hash_ignores_source_and_changes_with_content() {
        let original = input();
        let mut changed_source = input();
        changed_source.source = "import:csv".to_owned();
        assert_eq!(
            compute_content_hash(&original),
            compute_content_hash(&changed_source)
        );

        let mut changed_amount = input();
        changed_amount.lines[0].amount = Yen::new(110_001);
        changed_amount.lines[1].amount = Yen::new(110_001);
        assert_ne!(
            compute_content_hash(&original),
            compute_content_hash(&changed_amount)
        );

        let mut changed_desc = input();
        changed_desc.description = "売上入金2".to_owned();
        assert_ne!(
            compute_content_hash(&original),
            compute_content_hash(&changed_desc)
        );

        let mut changed_tax = input();
        changed_tax.lines[1].tax_category = TaxCategory::TaxableSale8;
        assert_ne!(
            compute_content_hash(&original),
            compute_content_hash(&changed_tax)
        );
    }

    #[test]
    fn hash_is_64_hex_chars() {
        let hash = compute_content_hash(&input());
        assert_eq!(hash.len(), 64);
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(hash.bytes().all(|b| !b.is_ascii_uppercase()));
    }
}
