//! `imports`（履歴・仕訳取込）の統合テスト。

#![allow(
    clippy::assert_is_empty,
    clippy::panic_in_result_fn,
    clippy::unwrap_used,
    reason = "テストでは assert と unwrap で失敗を表す"
)]

use choai_core::{
    Account, AccountCategory, AmountLayout, CandidateStatus, ColumnRef, CsvEncoding,
    CsvImportProfile, FiscalYearStatus, SourceKind, TaxCategory, TaxYear, Yen,
};
use choai_store::{Db, StoreError};

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
}

fn account(code: &str, name: &str, category: AccountCategory) -> Account {
    Account::new(code, name, category).unwrap()
}

fn setup(db: &Db) {
    db.create_fiscal_year(year(2025)).unwrap();
    for item in [
        account("1111", "普通預金", AccountCategory::Asset),
        account("2111", "買掛金", AccountCategory::Liability),
        account("4111", "売上", AccountCategory::Revenue),
        account("5211", "消耗品費", AccountCategory::Expense),
        account("5311", "返金", AccountCategory::Expense),
    ] {
        db.insert_account(&item).unwrap();
    }
}

fn bank_profile() -> CsvImportProfile {
    CsvImportProfile {
        source: "bank_a".to_owned(),
        kind: SourceKind::BankCsv,
        base_account: "1111".to_owned(),
        base_side_for_positive: choai_core::Side::Debit,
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

#[test]
fn import_sources_schema_constraints() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    assert_eq!(db.schema_version()?, 10);
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO import_sources
               (source, kind, file_name, file_sha256, rows_total, rows_imported, rows_duplicate)
             VALUES ('bank_a', 'bank_csv', NULL, ?1, 3, 2, 1)",
            ["a".repeat(64)],
        )?;
        assert!(
            conn.execute(
                "INSERT INTO import_sources
                   (source, kind, file_name, file_sha256, rows_total, rows_imported, rows_duplicate)
                 VALUES ('bank_a', 'bank_csv', NULL, ?1, 1, 0, 0)",
                ["a".repeat(64)],
            )
            .is_err()
        );
        assert!(
            conn.execute(
                "INSERT INTO import_sources
                   (source, kind, file_name, file_sha256, rows_total, rows_imported, rows_duplicate)
                 VALUES ('bank_a', 'other', NULL, ?1, 1, 0, 0)",
                ["b".repeat(64)],
            )
            .is_err()
        );
        assert!(
            conn.execute(
                "INSERT INTO import_sources
                   (source, kind, file_name, file_sha256, rows_total, rows_imported, rows_duplicate)
                 VALUES ('bank_a', 'bank_csv', NULL, ?1, 1, 1, 1)",
                ["c".repeat(64)],
            )
            .is_err()
        );
        assert!(
            conn.execute(
                "INSERT INTO import_sources
                   (source, kind, file_name, file_sha256, rows_total, rows_imported, rows_duplicate)
                 VALUES ('bank_a', 'bank_csv', '', ?1, 1, 0, 0)",
                ["d".repeat(64)],
            )
            .is_err()
        );
        Ok(())
    })?;
    Ok(())
}

#[test]
fn preview_apply_and_reimport() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let csv = "date,amount,description,counterparty\n\
               2025/08/01,\"10,000\",売上,顧客A\n\
               2025/08/02,-500,文房具,\n\
               2025/08/02,-500,文房具,\n";
    let profile = bank_profile();
    let preview = db.preview_csv_import(&profile, Some("bank.csv"), csv.as_bytes())?;
    assert_eq!(preview.encoding, CsvEncoding::Utf8);
    assert_eq!(preview.source, "bank_a");
    assert_eq!(preview.kind, SourceKind::BankCsv);
    assert_eq!(preview.file_name.as_deref(), Some("bank.csv"));
    assert_eq!(preview.file_sha256.len(), 64);
    assert_eq!(preview.rows_total, 3);
    assert_eq!(preview.summary.new, 2);
    assert_eq!(preview.summary.duplicate_in_file, 1);
    assert_eq!(preview.summary.invalid, 0);
    assert_eq!(preview.candidates[1].row_number, 3);
    assert_eq!(
        preview.candidates[2].status,
        CandidateStatus::DuplicateInFile
    );
    // preview は DB を変えない。
    assert!(db.list_journals(year(2025))?.is_empty());
    assert!(db.list_import_sources()?.is_empty());

    let applied = db.apply_csv_import(&profile, Some("bank.csv"), csv.as_bytes())?;
    assert_eq!(applied.rows_imported, 2);
    assert_eq!(applied.rows_duplicate, 1);
    assert_eq!(applied.journal_ids.len(), 2);
    assert_eq!(applied.preview.file_sha256, preview.file_sha256);
    let journals = db.list_journals(year(2025))?;
    assert_eq!(journals.len(), 2);
    assert_eq!(journals[0].id, applied.journal_ids[0]);
    assert_eq!(journals[0].source, "import:bank_a");
    assert_eq!(journals[0].description, "売上");
    assert_eq!(journals[0].counterparty.as_deref(), Some("顧客A"));
    assert_eq!(journals[0].lines[0].account_code, "1111");
    assert_eq!(journals[0].lines[0].amount, Yen::new(10_000));
    assert_eq!(journals[1].description, "文房具");
    assert_eq!(journals[1].lines[0].account_code, "5211");
    assert_eq!(
        journals[1].lines[0].tax_category,
        TaxCategory::TaxablePurchase10
    );
    assert_eq!(journals[1].lines[1].account_code, "1111");
    assert_eq!(journals[1].lines[1].amount, Yen::new(500));

    let sources = db.list_import_sources()?;
    assert_eq!(sources.len(), 1);
    let record = &sources[0];
    assert_eq!(record.id, applied.import_id);
    assert_eq!(record.source, "bank_a");
    assert_eq!(record.kind, SourceKind::BankCsv);
    assert_eq!(record.file_name.as_deref(), Some("bank.csv"));
    assert_eq!(record.file_sha256, preview.file_sha256);
    assert!(record.imported_at.chars().count() >= 20);
    assert_eq!(record.rows_total, 3);
    assert_eq!(record.rows_imported, 2);
    assert_eq!(record.rows_duplicate, 1);
    assert_eq!(
        db.get_import_source(applied.import_id)?,
        Some(record.clone())
    );
    assert_eq!(db.get_import_source(999)?, None);
    assert!(db.verify_ledger()?.is_ok());

    // 同じファイルの再取込は preview / apply とも拒否。
    assert!(matches!(
        db.preview_csv_import(&profile, Some("bank.csv"), csv.as_bytes()),
        Err(StoreError::ImportAlreadyImported(_))
    ));
    assert!(matches!(
        db.apply_csv_import(&profile, Some("bank.csv"), csv.as_bytes()),
        Err(StoreError::ImportAlreadyImported(_))
    ));

    // 別のファイル（同じ内容）は全件重複でも成功し、履歴が増える。
    let copied = "date,amount,description,counterparty\r\n\
                  2025/08/01,\"10,000\",売上,顧客A\r\n\
                  2025/08/02,-500,文房具,\r\n\
                  2025/08/02,-500,文房具,\r\n";
    let second = db.apply_csv_import(&profile, Some("bank2.csv"), copied.as_bytes())?;
    assert_ne!(second.preview.file_sha256, preview.file_sha256);
    assert_eq!(second.rows_imported, 0);
    assert_eq!(second.rows_duplicate, 3);
    assert_eq!(second.preview.summary.duplicate_existing, 3);
    assert_eq!(second.preview.summary.duplicate_in_file, 0);
    assert!(second.journal_ids.is_empty());
    assert_eq!(db.list_import_sources()?.len(), 2);
    assert_eq!(db.list_journals(year(2025))?.len(), 2);
    Ok(())
}

#[test]
fn invalid_row_rolls_back_everything() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let csv = "date,amount,description,counterparty\n\
               2025/08/01,100,正常,\n\
               2025/99/01,200,異常,\n";
    let profile = bank_profile();
    let preview = db.preview_csv_import(&profile, None, csv.as_bytes())?;
    assert_eq!(preview.summary.new, 1);
    assert_eq!(preview.summary.invalid, 1);
    let error = db
        .apply_csv_import(&profile, None, csv.as_bytes())
        .unwrap_err();
    match error {
        StoreError::ImportHasInvalidRows(rows) => {
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].row_number, 3);
            assert!(rows[0].message.contains("日付"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
    assert!(db.list_journals(year(2025))?.is_empty());
    assert!(db.list_import_sources()?.is_empty());
    Ok(())
}

#[test]
fn apply_failures_roll_back_journals_and_history() -> Result<(), Box<dyn std::error::Error>> {
    let profile = bank_profile();
    let csv = "date,amount,description,counterparty\n\
               2025/08/01,100,売上,\n";

    // 会計年度が無い。
    let db = Db::open_in_memory()?;
    assert!(matches!(
        db.apply_csv_import(&profile, None, csv.as_bytes()),
        Err(StoreError::FiscalYearNotFound(2025))
    ));
    assert!(db.list_journals(year(2025)).is_err());

    // 会計年度が閉じている。
    setup(&db);
    db.set_fiscal_year_status(year(2025), FiscalYearStatus::Closed)?;
    assert!(matches!(
        db.apply_csv_import(&profile, None, csv.as_bytes()),
        Err(StoreError::FiscalYearClosed(2025))
    ));
    assert!(db.list_import_sources()?.is_empty());
    db.set_fiscal_year_status(year(2025), FiscalYearStatus::Open)?;

    // 勘定科目が無い。
    let mut missing = profile;
    missing.source = "bank_missing".to_owned();
    missing.negative_counter_account = "5999".to_owned();
    let csv_negative = "date,amount,description,counterparty\n\
                        2025/08/01,-100,支出,\n";
    assert!(matches!(
        db.apply_csv_import(&missing, None, csv_negative.as_bytes()),
        Err(StoreError::Ledger(
            choai_core::LedgerError::AccountNotFound(_)
        ))
    ));
    assert!(db.list_journals(year(2025))?.is_empty());
    assert!(db.list_import_sources()?.is_empty());
    Ok(())
}

#[test]
fn shift_jis_and_filename_validation() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    setup(&db);
    let csv = "date,amount,description,counterparty\r\n\
               2025/09/01,1200,売上入金,顧客B\r\n";
    let (encoded, _, had_errors) = encoding_rs::SHIFT_JIS.encode(csv);
    assert!(!had_errors);
    let applied = db.apply_csv_import(&bank_profile(), Some("bank_sjis.csv"), &encoded)?;
    assert_eq!(applied.preview.encoding, CsvEncoding::ShiftJis);
    assert_eq!(applied.rows_imported, 1);
    let journals = db.list_journals(year(2025))?;
    assert_eq!(journals[0].description, "売上入金");

    let too_long = "a".repeat(257);
    assert!(matches!(
        db.preview_csv_import(&bank_profile(), Some(&too_long), encoded.as_ref()),
        Err(StoreError::Imports(
            choai_core::ImportsError::InvalidFileName(_)
        ))
    ));
    Ok(())
}
