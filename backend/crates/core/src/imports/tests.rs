//! `imports` のテスト。

use std::collections::HashMap;

use super::*;
use crate::ledger::compute_content_hash;
use crate::{Side, TaxCategory};

fn profile_signed() -> CsvImportProfile {
    CsvImportProfile {
        source: "bank_a".to_owned(),
        kind: SourceKind::BankCsv,
        base_account: "1111".to_owned(),
        base_side_for_positive: Side::Debit,
        positive_counter_account: "4111".to_owned(),
        negative_counter_account: "5211".to_owned(),
        positive_tax_category: TaxCategory::OutOfScope,
        negative_tax_category: TaxCategory::TaxablePurchase10,
        date_column: ColumnRef::Name("date".to_owned()),
        amount: AmountLayout::Signed {
            column: ColumnRef::Name("amount".to_owned()),
        },
        description_column: ColumnRef::Name("description".to_owned()),
        counterparty_column: Some(ColumnRef::Name("counterparty".to_owned())),
        header_rows: 1,
        footer_rows: 0,
    }
}

fn profile_withdrawal() -> CsvImportProfile {
    CsvImportProfile {
        source: "bank_b".to_owned(),
        kind: SourceKind::BankCsv,
        base_account: "1120".to_owned(),
        base_side_for_positive: Side::Debit,
        positive_counter_account: "4111".to_owned(),
        negative_counter_account: "5211".to_owned(),
        positive_tax_category: TaxCategory::OutOfScope,
        negative_tax_category: TaxCategory::OutOfScope,
        date_column: ColumnRef::Index(0),
        amount: AmountLayout::WithdrawalDeposit {
            withdrawal: ColumnRef::Index(1),
            deposit: ColumnRef::Index(2),
        },
        description_column: ColumnRef::Index(3),
        counterparty_column: None,
        header_rows: 1,
        footer_rows: 0,
    }
}

fn profile_card() -> CsvImportProfile {
    CsvImportProfile {
        source: "card_x".to_owned(),
        kind: SourceKind::CardCsv,
        base_account: "2111".to_owned(),
        base_side_for_positive: Side::Credit,
        positive_counter_account: "5211".to_owned(),
        negative_counter_account: "5311".to_owned(),
        positive_tax_category: TaxCategory::TaxablePurchase10,
        negative_tax_category: TaxCategory::OutOfScope,
        date_column: ColumnRef::Name("利用日".to_owned()),
        amount: AmountLayout::Signed {
            column: ColumnRef::Name("金額".to_owned()),
        },
        description_column: ColumnRef::Name("摘要".to_owned()),
        counterparty_column: None,
        header_rows: 1,
        footer_rows: 1,
    }
}

fn no_existing() -> HashMap<String, i64> {
    HashMap::new()
}

#[test]
fn amount_formats() {
    assert_eq!(parse_yen_amount("1,234").unwrap(), 1_234);
    assert_eq!(parse_yen_amount(" -1,234 ").unwrap(), -1_234);
    assert_eq!(parse_yen_amount("¥1,000").unwrap(), 1_000);
    assert_eq!(parse_yen_amount("￥-500").unwrap(), -500);
    assert_eq!(parse_yen_amount("(1,234)").unwrap(), -1_234);
    assert_eq!(parse_yen_amount("−500").unwrap(), -500);
    assert_eq!(parse_yen_amount("+500").unwrap(), 500);
    assert_eq!(parse_yen_amount("0").unwrap(), 0);
    for bad in [
        "",
        " ",
        "1.5",
        "１２３",
        "1,,2",
        ",1",
        "1,",
        "1 000",
        "--1",
        "(1,000)-",
        "abc",
        "99999999999999999999",
    ] {
        assert!(parse_yen_amount(bad).is_err(), "expected error: {bad:?}");
    }
}

#[test]
fn date_formats() {
    assert_eq!(parse_csv_date("2025-01-05").unwrap().as_str(), "2025-01-05");
    assert_eq!(parse_csv_date("2025/1/5").unwrap().as_str(), "2025-01-05");
    assert_eq!(
        parse_csv_date("2025年1月5日").unwrap().as_str(),
        "2025-01-05"
    );
    assert_eq!(parse_csv_date("20250105").unwrap().as_str(), "2025-01-05");
    assert!(parse_csv_date("令和7年1月5日").is_err());
    assert!(parse_csv_date("2025-02-30").is_err());
}

#[test]
fn signed_csv_builds_journals_with_bom_crlf_quotes() {
    let csv = "\u{feff}date,amount,description,counterparty\r\n\
               2025/01/05,\"1,000\",\"売上, 入金\",顧客A\r\n\
               2025-01-06,-500,\"手数料 \"\"明細\"\"\",\r\n\
               \r\n";
    let preview = preview_csv(
        &profile_signed(),
        Some("bank.csv"),
        csv.as_bytes(),
        &no_existing(),
    )
    .unwrap();
    assert_eq!(preview.encoding, CsvEncoding::Utf8);
    assert_eq!(preview.rows_total, 2);
    assert_eq!(preview.summary.new, 2);
    assert_eq!(preview.candidates.len(), 2);

    let first = &preview.candidates[0];
    assert_eq!(first.row_number, 2);
    assert_eq!(first.date.as_ref().unwrap().as_str(), "2025-01-05");
    assert_eq!(first.amount, Some(1_000));
    let journal = first.journal.as_ref().unwrap();
    assert_eq!(journal.source, "import:bank_a");
    assert_eq!(journal.description, "売上, 入金");
    assert_eq!(journal.counterparty.as_deref(), Some("顧客A"));
    assert_eq!(journal.lines.len(), 2);
    assert_eq!(journal.lines[0].side, Side::Debit);
    assert_eq!(journal.lines[0].account_code, "1111");
    assert_eq!(journal.lines[0].amount.as_i64(), 1_000);
    assert_eq!(journal.lines[0].tax_category, TaxCategory::OutOfScope);
    assert_eq!(journal.lines[1].side, Side::Credit);
    assert_eq!(journal.lines[1].account_code, "4111");
    assert_eq!(journal.lines[1].amount.as_i64(), 1_000);
    assert_eq!(journal.lines[1].tax_category, TaxCategory::OutOfScope);

    let second = &preview.candidates[1];
    assert_eq!(second.row_number, 3);
    assert_eq!(second.amount, Some(-500));
    let journal = second.journal.as_ref().unwrap();
    assert_eq!(journal.description, "手数料 \"明細\"");
    assert_eq!(journal.counterparty, None);
    assert_eq!(journal.lines[0].side, Side::Debit);
    assert_eq!(journal.lines[0].account_code, "5211");
    assert_eq!(
        journal.lines[0].tax_category,
        TaxCategory::TaxablePurchase10
    );
    assert_eq!(journal.lines[1].side, Side::Credit);
    assert_eq!(journal.lines[1].account_code, "1111");
    assert_eq!(journal.lines[1].amount.as_i64(), 500);
}

#[test]
fn card_positive_increases_liability_on_credit() {
    let csv = "利用日,金額,摘要\r\n\
               2025/02/01,\"3,000\",書籍\r\n\
               2025/02/10,\"-1,000\",返金\r\n\
               合計,2,000,\r\n";
    let preview = preview_csv(&profile_card(), None, csv.as_bytes(), &no_existing()).unwrap();
    assert_eq!(preview.rows_total, 2);
    assert_eq!(preview.summary.new, 2);
    let purchase = preview.candidates[0].journal.as_ref().unwrap();
    assert_eq!(purchase.lines[0].side, Side::Debit);
    assert_eq!(purchase.lines[0].account_code, "5211");
    assert_eq!(
        purchase.lines[0].tax_category,
        TaxCategory::TaxablePurchase10
    );
    assert_eq!(purchase.lines[1].side, Side::Credit);
    assert_eq!(purchase.lines[1].account_code, "2111");
    let refund = preview.candidates[1].journal.as_ref().unwrap();
    assert_eq!(refund.lines[0].side, Side::Debit);
    assert_eq!(refund.lines[0].account_code, "2111");
    assert_eq!(refund.lines[1].side, Side::Credit);
    assert_eq!(refund.lines[1].account_code, "5311");
    assert_eq!(refund.lines[1].tax_category, TaxCategory::OutOfScope);
}

#[test]
fn withdrawal_deposit_skips_zero_and_rejects_both_positive() {
    let csv = "date,withdrawal,deposit,description\n\
               2025/03/01,,5000,入金\n\
               2025/03/02,\"1,500\",,支払\n\
               2025/03/03,,,空行取引\n\
               2025/03/04,100,200,両方\n";
    let preview = preview_csv(&profile_withdrawal(), None, csv.as_bytes(), &no_existing()).unwrap();
    assert_eq!(preview.rows_total, 3);
    assert_eq!(preview.summary.new, 2);
    assert_eq!(preview.summary.invalid, 1);
    assert_eq!(preview.candidates.len(), 3);
    assert_eq!(preview.candidates[0].amount, Some(5_000));
    assert_eq!(preview.candidates[1].amount, Some(-1_500));
    assert_eq!(preview.candidates[2].row_number, 5);
    assert!(matches!(
        preview.candidates[2].status,
        CandidateStatus::Invalid { .. }
    ));
}

#[test]
fn duplicates_existing_and_in_file() {
    let csv = "date,amount,description,counterparty\n\
               2025/04/01,100,ランチ,\n\
               2025/04/01,100,ランチ,\n\
               2025/04/02,200,コーヒー,\n";
    let first = preview_csv(&profile_signed(), None, csv.as_bytes(), &no_existing()).unwrap();
    assert_eq!(first.summary.new, 2);
    assert_eq!(first.summary.duplicate_in_file, 1);
    assert_eq!(first.candidates[1].status, CandidateStatus::DuplicateInFile);
    assert_eq!(first.candidates[2].status, CandidateStatus::New);

    let hash = first.candidates[2].content_hash.clone().unwrap();
    let mut existing = HashMap::new();
    existing.insert(hash, 42_i64);
    let second = preview_csv(&profile_signed(), None, csv.as_bytes(), &existing).unwrap();
    assert_eq!(second.summary.new, 1);
    assert_eq!(second.summary.duplicate_existing, 1);
    assert_eq!(second.summary.duplicate_in_file, 1);
    assert_eq!(
        second.candidates[2].status,
        CandidateStatus::DuplicateExisting { journal_id: 42 }
    );
}

#[test]
fn invalid_rows_keep_partial_values_and_report_row_numbers() {
    let csv = "date,amount,description,counterparty\n\
               2025/13/40,abc,摘要,12345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890123456789012345678901234567890
\
               2025-01-01,0,ゼロ,\n\
               2025-01-01,100,\n\
               2025-01-01,100,列不足\n";
    let preview = preview_csv(&profile_signed(), None, csv.as_bytes(), &no_existing()).unwrap();
    assert_eq!(preview.rows_total, 4);
    assert_eq!(preview.summary.invalid, 4);
    let first = &preview.candidates[0];
    assert_eq!(first.row_number, 2);
    assert_eq!(first.amount, None);
    assert!(first.description.is_some());
    assert_eq!(first.counterparty, None);
    match &first.status {
        CandidateStatus::Invalid { message } => {
            assert!(message.contains("日付"));
            assert!(message.contains("金額"));
            assert!(message.contains("取引先"));
        }
        other => panic!("unexpected status: {other:?}"),
    }
    assert_eq!(preview.candidates[1].amount, None);
    assert_eq!(preview.candidates[2].row_number, 4);
    assert!(matches!(
        preview.candidates[2].status,
        CandidateStatus::Invalid { .. }
    ));
    assert!(matches!(
        preview.candidates[3].status,
        CandidateStatus::Invalid { .. }
    ));
}

#[test]
fn shift_jis_csv_is_decoded() {
    let csv = "date,amount,description,counterparty\r\n\
               2025/05/01,1200,売上入金,顧客B\r\n";
    let (encoded, _, had_errors) = encoding_rs::SHIFT_JIS.encode(csv);
    assert!(!had_errors);
    let preview = preview_csv(
        &profile_signed(),
        Some("bank_sjis.csv"),
        &encoded,
        &no_existing(),
    )
    .unwrap();
    assert_eq!(preview.encoding, CsvEncoding::ShiftJis);
    let journal = preview.candidates[0].journal.as_ref().unwrap();
    assert_eq!(journal.description, "売上入金");
    assert_eq!(journal.counterparty.as_deref(), Some("顧客B"));
}

#[test]
fn profile_and_file_errors() {
    let valid = profile_signed();
    assert!(matches!(
        preview_csv(&valid, Some(""), b"", &no_existing()).unwrap_err(),
        ImportsError::InvalidFileName(_)
    ));
    assert!(matches!(
        preview_csv(&valid, Some(&"a".repeat(257)), b"", &no_existing()).unwrap_err(),
        ImportsError::InvalidFileName(_)
    ));
    let mut bad = valid.clone();
    bad.source = "Bad Source".to_owned();
    assert!(matches!(
        preview_csv(&bad, None, b"", &no_existing()).unwrap_err(),
        ImportsError::InvalidSource(_)
    ));
    let mut bad = valid.clone();
    bad.base_account = "6111".to_owned();
    assert!(matches!(
        preview_csv(&bad, None, b"", &no_existing()).unwrap_err(),
        ImportsError::InvalidAccount(_)
    ));
    let mut bad = valid.clone();
    bad.negative_counter_account = "1111".to_owned();
    assert!(matches!(
        preview_csv(&bad, None, b"", &no_existing()).unwrap_err(),
        ImportsError::SameAccount(_)
    ));
    let mut bad = valid.clone();
    bad.header_rows = 0;
    assert!(matches!(
        preview_csv(&bad, None, b"a,b\n", &no_existing()).unwrap_err(),
        ImportsError::InvalidProfile(_)
    ));
    let mut bad = valid.clone();
    bad.date_column = ColumnRef::Name("missing".to_owned());
    assert!(matches!(
        preview_csv(
            &bad,
            None,
            b"date,amount,description,counterparty\n",
            &no_existing()
        )
        .unwrap_err(),
        ImportsError::InvalidProfile(_)
    ));
    let mut bad = valid.clone();
    bad.amount = AmountLayout::Signed {
        column: ColumnRef::Index(9),
    };
    assert!(matches!(
        preview_csv(
            &bad,
            None,
            b"date,amount,description,counterparty\n",
            &no_existing()
        )
        .unwrap_err(),
        ImportsError::InvalidProfile(_)
    ));
    let mut bad = valid.clone();
    bad.description_column = ColumnRef::Name("counterparty".to_owned());
    let dup_header = "date,amount,description,counterparty,counterparty\n";
    assert!(matches!(
        preview_csv(&bad, None, dup_header.as_bytes(), &no_existing()).unwrap_err(),
        ImportsError::InvalidProfile(_)
    ));
    // UTF-16 BOM
    assert!(matches!(
        preview_csv(&valid, None, &[0xFF, 0xFE, b'a'], &no_existing()).unwrap_err(),
        ImportsError::Encoding(_)
    ));
    // header + footer > records
    let mut bad = valid;
    bad.footer_rows = 10;
    assert!(matches!(
        preview_csv(
            &bad,
            None,
            b"date,amount,description,counterparty\n",
            &no_existing()
        )
        .unwrap_err(),
        ImportsError::InvalidCsv(_)
    ));
}

#[test]
fn hash_matches_ledger_function() {
    let csv = "date,amount,description,counterparty\n\
               2025/06/01,500,テスト,\n";
    let preview = preview_csv(&profile_signed(), None, csv.as_bytes(), &no_existing()).unwrap();
    let candidate = &preview.candidates[0];
    let journal = candidate.journal.as_ref().unwrap();
    assert_eq!(
        candidate.content_hash.as_deref(),
        Some(compute_content_hash(journal).as_str())
    );
    assert_eq!(preview.file_sha256.len(), 64);
}
