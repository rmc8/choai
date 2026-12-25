//! プロファイル検証・列解決・行から仕訳候補への変換。

use csv::StringRecord;

use super::amount;
use super::date;
use super::{AmountLayout, ColumnRef, CsvImportProfile, ImportsError};
use crate::IsoDate;
use crate::ledger::{JournalLine, NewJournal, Side, TaxCategory};

pub(super) struct ResolvedColumns {
    pub(super) date: usize,
    pub(super) amount: AmountColumns,
    pub(super) description: usize,
    pub(super) counterparty: Option<usize>,
    pub(super) max_index: usize,
}

pub(super) enum AmountColumns {
    Signed(usize),
    WithdrawalDeposit { withdrawal: usize, deposit: usize },
}

pub(super) struct RowBuild {
    pub(super) date: IsoDate,
    pub(super) amount: i64,
    pub(super) description: String,
    pub(super) counterparty: Option<String>,
    pub(super) journal: NewJournal,
}

pub(super) enum RowOutcome {
    Skip,
    Valid(RowBuild),
    Invalid {
        date: Option<IsoDate>,
        amount: Option<i64>,
        description: Option<String>,
        counterparty: Option<String>,
        message: String,
    },
}

pub(super) fn validate(profile: &CsvImportProfile) -> Result<(), ImportsError> {
    if !valid_source(&profile.source) {
        return Err(ImportsError::InvalidSource(profile.source.clone()));
    }
    for account in [
        &profile.base_account,
        &profile.positive_counter_account,
        &profile.negative_counter_account,
    ] {
        if !valid_account(account) {
            return Err(ImportsError::InvalidAccount(account.clone()));
        }
    }
    if profile.base_account == profile.positive_counter_account
        || profile.base_account == profile.negative_counter_account
    {
        return Err(ImportsError::SameAccount(profile.base_account.clone()));
    }
    Ok(())
}

fn valid_source(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.is_empty() || bytes.len() > 32 {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes[1..].iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_' || *byte == b'-'
    })
}

fn valid_account(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 4 && bytes.iter().all(u8::is_ascii_digit) && (b'1'..=b'5').contains(&bytes[0])
}

pub(super) fn resolve(
    profile: &CsvImportProfile,
    header: Option<&StringRecord>,
) -> Result<ResolvedColumns, ImportsError> {
    let date = find(header, &profile.date_column, "日付列")?;
    let description = find(header, &profile.description_column, "摘要列")?;
    let counterparty = profile
        .counterparty_column
        .as_ref()
        .map(|column| find(header, column, "取引先列"))
        .transpose()?;
    let amount = match &profile.amount {
        AmountLayout::Signed { column } => AmountColumns::Signed(find(header, column, "金額列")?),
        AmountLayout::WithdrawalDeposit {
            withdrawal,
            deposit,
        } => AmountColumns::WithdrawalDeposit {
            withdrawal: find(header, withdrawal, "出金列")?,
            deposit: find(header, deposit, "入金列")?,
        },
    };
    let mut max_index = date.max(description);
    if let Some(index) = counterparty {
        max_index = max_index.max(index);
    }
    match &amount {
        AmountColumns::Signed(index) => max_index = max_index.max(*index),
        AmountColumns::WithdrawalDeposit {
            withdrawal,
            deposit,
        } => max_index = max_index.max(*withdrawal).max(*deposit),
    }
    Ok(ResolvedColumns {
        date,
        amount,
        description,
        counterparty,
        max_index,
    })
}

fn find(
    header: Option<&StringRecord>,
    column: &ColumnRef,
    label: &str,
) -> Result<usize, ImportsError> {
    match column {
        ColumnRef::Index(index) => {
            if let Some(header) = header
                && *index >= header.len()
            {
                return Err(ImportsError::InvalidProfile(format!(
                    "{label}: 列番号 {index} がヘッダの列数 {} を超えています",
                    header.len()
                )));
            }
            Ok(*index)
        }
        ColumnRef::Name(name) => {
            let Some(header) = header else {
                return Err(ImportsError::InvalidProfile(format!(
                    "{label}: 列名指定にはヘッダ行が必要です（{name}）"
                )));
            };
            let target = name.trim();
            if target.is_empty() {
                return Err(ImportsError::InvalidProfile(format!(
                    "{label}: 列名が空です"
                )));
            }
            let matches: Vec<usize> = header
                .iter()
                .enumerate()
                .filter(|(_, cell)| cell.trim() == target)
                .map(|(index, _)| index)
                .collect();
            match matches.as_slice() {
                [] => Err(ImportsError::InvalidProfile(format!(
                    "{label}: 列が見つかりません: {name}"
                ))),
                [index] => Ok(*index),
                _ => Err(ImportsError::InvalidProfile(format!(
                    "{label}: 同名の列が複数あります: {name}"
                ))),
            }
        }
    }
}

enum ParsedAmount {
    Skip,
    Valid(i64),
    Invalid {
        amount: Option<i64>,
        messages: Vec<String>,
    },
}

fn parse_amount_cells(columns: &ResolvedColumns, record: &StringRecord) -> ParsedAmount {
    let cell = |index: usize| record.get(index).unwrap_or("");
    match &columns.amount {
        AmountColumns::Signed(index) => match amount::parse_amount(cell(*index)) {
            Ok(0) => ParsedAmount::Invalid {
                amount: None,
                messages: vec!["金額が0です".to_owned()],
            },
            Ok(value) => ParsedAmount::Valid(value),
            Err(message) => ParsedAmount::Invalid {
                amount: None,
                messages: vec![format!("金額: {message}")],
            },
        },
        AmountColumns::WithdrawalDeposit {
            withdrawal,
            deposit,
        } => {
            let withdrawal_value = amount::parse_optional_amount(cell(*withdrawal));
            let deposit_value = amount::parse_optional_amount(cell(*deposit));
            let (w, d) = match (withdrawal_value, deposit_value) {
                (Ok(w), Ok(d)) => (w, d),
                (Err(e), _) => {
                    return ParsedAmount::Invalid {
                        amount: None,
                        messages: vec![format!("出金: {e}")],
                    };
                }
                (_, Err(e)) => {
                    return ParsedAmount::Invalid {
                        amount: None,
                        messages: vec![format!("入金: {e}")],
                    };
                }
            };
            if w == 0 && d == 0 {
                return ParsedAmount::Skip;
            }
            if w < 0 || d < 0 {
                return ParsedAmount::Invalid {
                    amount: None,
                    messages: vec!["出金・入金列に負の値があります".to_owned()],
                };
            }
            if w > 0 && d > 0 {
                return ParsedAmount::Invalid {
                    amount: None,
                    messages: vec!["出金と入金の両方に金額があります".to_owned()],
                };
            }
            if w > 0 {
                if let Some(value) = w.checked_neg() {
                    ParsedAmount::Valid(value)
                } else {
                    ParsedAmount::Invalid {
                        amount: None,
                        messages: vec!["出金額が大きすぎます".to_owned()],
                    }
                }
            } else {
                ParsedAmount::Valid(d)
            }
        }
    }
}

fn parse_text_fields(
    columns: &ResolvedColumns,
    record: &StringRecord,
    errors: &mut Vec<String>,
) -> (Option<IsoDate>, Option<String>, Option<String>) {
    let cell = |index: usize| record.get(index).unwrap_or("");
    let date = match date::parse_csv_date(cell(columns.date)) {
        Ok(value) => Some(value),
        Err(message) => {
            errors.push(format!("日付: {message}"));
            None
        }
    };
    let description_raw = cell(columns.description).trim();
    let description = if description_raw.is_empty() {
        errors.push("摘要が空です".to_owned());
        None
    } else if description_raw.chars().count() > 256 {
        errors.push("摘要が 256 文字を超えています".to_owned());
        None
    } else {
        Some(description_raw.to_owned())
    };
    let counterparty = columns.counterparty.and_then(|index| {
        let raw = cell(index).trim();
        if raw.is_empty() {
            None
        } else if raw.chars().count() > 128 {
            errors.push("取引先が 128 文字を超えています".to_owned());
            None
        } else {
            Some(raw.to_owned())
        }
    });
    (date, description, counterparty)
}

fn build_journal(
    profile: &CsvImportProfile,
    date: &IsoDate,
    amount: i64,
    description: &str,
    counterparty: Option<&str>,
) -> Result<NewJournal, String> {
    let magnitude = if amount < 0 {
        amount
            .checked_neg()
            .ok_or_else(|| "金額が大きすぎます".to_owned())?
    } else {
        amount
    };
    let positive = amount > 0;
    let base_side = if positive {
        profile.base_side_for_positive
    } else {
        opposite(profile.base_side_for_positive)
    };
    let (counter_account, counter_tax) = if positive {
        (
            profile.positive_counter_account.as_str(),
            profile.positive_tax_category,
        )
    } else {
        (
            profile.negative_counter_account.as_str(),
            profile.negative_tax_category,
        )
    };
    let (debit_account, debit_tax, credit_account, credit_tax) = match base_side {
        Side::Debit => (
            profile.base_account.as_str(),
            TaxCategory::OutOfScope,
            counter_account,
            counter_tax,
        ),
        Side::Credit => (
            counter_account,
            counter_tax,
            profile.base_account.as_str(),
            TaxCategory::OutOfScope,
        ),
    };
    let amount_yen = crate::Yen::new(magnitude);
    Ok(NewJournal {
        date: date.clone(),
        description: description.to_owned(),
        counterparty: counterparty.map(str::to_owned),
        source: format!("import:{}", profile.source),
        lines: vec![
            JournalLine {
                side: Side::Debit,
                account_code: debit_account.to_owned(),
                amount: amount_yen,
                tax_category: debit_tax,
            },
            JournalLine {
                side: Side::Credit,
                account_code: credit_account.to_owned(),
                amount: amount_yen,
                tax_category: credit_tax,
            },
        ],
    })
}

pub(super) fn build_row(
    profile: &CsvImportProfile,
    columns: &ResolvedColumns,
    record: &StringRecord,
) -> RowOutcome {
    let mut errors = Vec::new();
    let amount = match parse_amount_cells(columns, record) {
        ParsedAmount::Skip => return RowOutcome::Skip,
        ParsedAmount::Valid(value) => Some(value),
        ParsedAmount::Invalid { amount, messages } => {
            errors.extend(messages);
            amount
        }
    };
    let (date, description, counterparty) = parse_text_fields(columns, record, &mut errors);
    if !errors.is_empty() {
        return RowOutcome::Invalid {
            date,
            amount,
            description,
            counterparty,
            message: errors.join("; "),
        };
    }
    let (Some(date), Some(amount), Some(description)) = (date, amount, description) else {
        return RowOutcome::Invalid {
            date: None,
            amount: None,
            description: None,
            counterparty: None,
            message: "行の解釈に失敗しました".to_owned(),
        };
    };
    match build_journal(
        profile,
        &date,
        amount,
        &description,
        counterparty.as_deref(),
    ) {
        Ok(journal) => RowOutcome::Valid(RowBuild {
            date,
            amount,
            description,
            counterparty,
            journal,
        }),
        Err(message) => RowOutcome::Invalid {
            date: Some(date),
            amount: Some(amount),
            description: Some(description),
            counterparty,
            message,
        },
    }
}

const fn opposite(side: Side) -> Side {
    match side {
        Side::Debit => Side::Credit,
        Side::Credit => Side::Debit,
    }
}
