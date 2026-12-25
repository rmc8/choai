//! `choai-store` の `fx` モジュール（migration 0002・リポジトリ）の統合テスト。

#![allow(
    clippy::panic_in_result_fn,
    clippy::unwrap_used,
    reason = "テストでは unwrap と assert で失敗を表す"
)]

use choai_core::{
    Currency, FxError, FxRate, IsoDate, NewFxRate, RateKind, RateOrigin, RateRequest, select_rate,
};
use choai_store::fx::{
    ImportMeta, ImportSummary, InsertOutcome, insert_rate, list_rates, lookup_rate,
};
use choai_store::{Db, StoreError};
use rusqlite::Connection;
use tempfile::TempDir;

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn rate(rate_date: &str, kind: RateKind, numerator: i64, source: &str) -> FxRate {
    FxRate::new(NewFxRate {
        rate_date: date(rate_date),
        base: Currency::Usd,
        quote: Currency::Jpy,
        kind,
        numerator,
        denominator: 100,
        source: source.to_owned(),
        origin: RateOrigin::BankPublic,
        acquired_on: date("2026-12-24"),
        verified_on: None,
    })
    .unwrap()
}

fn meta(source: &str) -> ImportMeta {
    ImportMeta {
        source: source.to_owned(),
        origin: RateOrigin::Csv,
        acquired_on: date("2026-12-24"),
        verified_on: Some(date("2026-12-25")),
    }
}

fn request(value: &str, kind: RateKind, source: &str) -> RateRequest {
    RateRequest {
        date: date(value),
        kind,
        source: source.to_owned(),
    }
}

fn temp_db_path() -> (TempDir, std::path::PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("choai.db");
    (dir, path)
}

#[test]
fn migrates_fresh_and_v1_databases_to_version_4() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db_path();
    let db = Db::open(&path)?;
    assert_eq!(db.schema_version()?, 10);
    drop(db);

    let (_dir2, v1_path) = temp_db_path();
    {
        let conn = Connection::open(&v1_path)?;
        conn.execute_batch(include_str!("../migrations/0001_journal_audit_log.sql"))?;
        conn.execute_batch("PRAGMA user_version = 1;")?;
    }
    let migrated = Db::open(&v1_path)?;
    assert_eq!(migrated.schema_version()?, 10);
    let has_fx: bool = migrated.with_conn(|conn| {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'fx_rates')",
            [],
            |row| row.get(0),
        )?;
        Ok(exists)
    })?;
    assert!(has_fx);
    Ok(())
}

#[test]
fn schema_constraints_are_enforced() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let insert = |sql: String| {
        db.with_conn(move |conn| {
            conn.execute(&sql, [])?;
            Ok(())
        })
    };
    let base = "INSERT INTO fx_rates \
        (rate_date, base, quote, kind, numerator, denominator, source, origin, acquired_on, verified_on) \
        VALUES ";

    // 正しい行は通る。
    insert(format!(
        "{base}('2026-12-24', 'USD', 'JPY', 'ttm', 16187, 100, 'mufg', 'bank_public', '2026-12-24', NULL)"
    ))?;

    let bad_rows = [
        "('2026-12-24', 'JPY', 'USD', 'ttm', 16187, 100, 'mufg', 'bank_public', '2026-12-24', NULL)",
        "('2026-12-24', 'USD', 'JPY', 'avg', 16187, 100, 'mufg', 'bank_public', '2026-12-24', NULL)",
        "('2026-12-24', 'USD', 'JPY', 'ttm', 0, 100, 'mufg', 'bank_public', '2026-12-24', NULL)",
        "('2026-12-24', 'USD', 'JPY', 'ttm', 16187, -100, 'mufg', 'bank_public', '2026-12-24', NULL)",
        "('2026-12-24', 'USD', 'JPY', 'ttm', 16187, 100, 'mufg', 'unknown', '2026-12-24', NULL)",
        "('2026-12-24', 'USD', 'JPY', 'ttm', 16187, 100, 'mufg', 'bank_public', '2026-12-24x', NULL)",
        "('2026-12-24', 'USD', 'JPY', 'tts', 16287, 100, 'aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa', 'bank_public', '2026-12-24', NULL)",
        // UNIQUE 制約違反（同じキー）
        "('2026-12-24', 'USD', 'JPY', 'ttm', 16187, 100, 'mufg', 'bank_public', '2026-12-24', NULL)",
    ];
    for row in bad_rows {
        let result = insert(format!("{base}{row}"));
        assert!(result.is_err(), "row should be rejected: {row}");
    }
    Ok(())
}

#[test]
fn insert_is_idempotent_and_rejects_conflicts() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let mut first = rate("2026-12-24", RateKind::Ttm, 16_187, "mufg");
    first.verified_on = Some(date("2026-12-25"));

    let outcome = db.with_conn(|conn| insert_rate(conn, &first))?;
    assert!(matches!(outcome, InsertOutcome::Inserted(id) if id > 0));

    let again = db.with_conn(|conn| insert_rate(conn, &first))?;
    assert_eq!(again, InsertOutcome::Unchanged);

    let conflicting = rate("2026-12-24", RateKind::Ttm, 16_150, "mufg");
    let error = db
        .with_conn(|conn| insert_rate(conn, &conflicting))
        .unwrap_err();
    assert!(matches!(
        error,
        StoreError::RateConflict {
            ref rate_date,
            ref kind,
            ref source_id,
        } if rate_date == "2026-12-24" && kind == "ttm" && source_id == "mufg"
    ));

    let rates = db.with_conn(list_rates)?;
    assert_eq!(rates.len(), 1);
    assert_eq!(rates[0], first);
    assert_eq!(rates[0].verified_on, Some(date("2026-12-25")));
    Ok(())
}

#[test]
fn list_orders_by_date_then_source_then_kind() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    for value in [
        rate("2026-12-25", RateKind::Ttm, 16_187, "mufg"),
        rate("2026-12-24", RateKind::Ttb, 16_087, "mufg"),
        rate("2026-12-24", RateKind::Tts, 16_287, "mufg"),
        rate("2026-12-24", RateKind::Ttm, 16_187, "mufg"),
        rate("2026-12-24", RateKind::Ttm, 16_100, "mizuho"),
    ] {
        db.with_conn(|conn| insert_rate(conn, &value))?;
    }

    let listed = db.with_conn(list_rates)?;
    let keys: Vec<(String, String, String)> = listed
        .iter()
        .map(|r| {
            (
                r.rate_date.as_str().to_owned(),
                r.source.clone(),
                r.kind.as_str().to_owned(),
            )
        })
        .collect();
    let expected = vec![
        ("2026-12-24", "mizuho", "ttm"),
        ("2026-12-24", "mufg", "ttb"),
        ("2026-12-24", "mufg", "ttm"),
        ("2026-12-24", "mufg", "tts"),
        ("2026-12-25", "mufg", "ttm"),
    ];
    let expected: Vec<(String, String, String)> = expected
        .into_iter()
        .map(|(d, s, k)| (d.to_owned(), s.to_owned(), k.to_owned()))
        .collect();
    assert_eq!(keys, expected);
    Ok(())
}

#[test]
fn lookup_selects_exact_date_then_nearest_prior() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    for value in [
        rate("2026-12-24", RateKind::Ttm, 16_150, "mufg"),
        rate("2026-12-25", RateKind::Ttm, 16_187, "mufg"),
        rate("2026-12-24", RateKind::Ttm, 16_000, "mizuho"),
        rate("2026-12-25", RateKind::Tts, 16_287, "mufg"),
    ] {
        db.with_conn(|conn| insert_rate(conn, &value))?;
    }

    // 同日一致。
    let exact =
        db.with_conn(|conn| lookup_rate(conn, &request("2026-12-25", RateKind::Ttm, "mufg")))?;
    assert!(!exact.shifted);
    assert_eq!(exact.used_date, date("2026-12-25"));
    assert_eq!(exact.rate.numerator, 16_187);

    // 休日（日曜）は直前の金曜へフォールバック。
    let holiday =
        db.with_conn(|conn| lookup_rate(conn, &request("2026-12-27", RateKind::Ttm, "mufg")))?;
    assert!(holiday.shifted);
    assert_eq!(holiday.requested_date, date("2026-12-27"));
    assert_eq!(holiday.used_date, date("2026-12-25"));
    assert_eq!(holiday.rate.numerator, 16_187);

    // 出所分離。
    let mizuho =
        db.with_conn(|conn| lookup_rate(conn, &request("2026-12-26", RateKind::Ttm, "mizuho")))?;
    assert!(mizuho.shifted);
    assert_eq!(mizuho.used_date, date("2026-12-24"));
    assert_eq!(mizuho.rate.numerator, 16_000);

    // 種別分離（tts のみ存在）。
    let tts =
        db.with_conn(|conn| lookup_rate(conn, &request("2026-12-27", RateKind::Tts, "mufg")))?;
    assert_eq!(tts.used_date, date("2026-12-25"));
    assert_eq!(tts.rate.numerator, 16_287);

    // 該当なし。
    for req in [
        request("2026-12-27", RateKind::Ttb, "mufg"),
        request("2026-12-27", RateKind::Ttm, "smbc"),
        request("2026-12-01", RateKind::Ttm, "mufg"),
    ] {
        let error = db.with_conn(|conn| lookup_rate(conn, &req)).unwrap_err();
        assert!(matches!(
            error,
            StoreError::Fx(FxError::RateNotFound { .. })
        ));
    }

    // 純粋関数 select_rate と同じ結果。
    let all = db.with_conn(list_rates)?;
    for req in [
        request("2026-12-25", RateKind::Ttm, "mufg"),
        request("2026-12-27", RateKind::Ttm, "mufg"),
        request("2026-12-26", RateKind::Ttm, "mizuho"),
        request("2026-12-27", RateKind::Tts, "mufg"),
    ] {
        let sql = db.with_conn(|conn| lookup_rate(conn, &req))?;
        let pure = select_rate(&all, &req)?;
        assert_eq!(sql, pure);
    }
    Ok(())
}

#[test]
fn import_csv_is_idempotent_and_propagates_meta() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let csv = "date,base,quote,kind,numerator,denominator\n\
               2026-12-23,USD,JPY,ttm,16187,100\n\
               2026-12-24,USD,JPY,tts,16287,100\n";
    let summary = db.import_fx_rates_csv(csv, &meta("mufg"))?;
    assert_eq!(
        summary,
        ImportSummary {
            inserted: 2,
            unchanged: 0
        }
    );

    let again = db.import_fx_rates_csv(csv, &meta("mufg"))?;
    assert_eq!(
        again,
        ImportSummary {
            inserted: 0,
            unchanged: 2
        }
    );

    let rates = db.with_conn(list_rates)?;
    assert_eq!(rates.len(), 2);
    assert_eq!(rates[0].source, "mufg");
    assert_eq!(rates[0].origin, RateOrigin::Csv);
    assert_eq!(rates[0].acquired_on, date("2026-12-24"));
    assert_eq!(rates[0].verified_on, Some(date("2026-12-25")));
    assert_eq!(rates[1].kind, RateKind::Tts);
    Ok(())
}

#[test]
fn import_csv_rolls_back_on_error() -> Result<(), Box<dyn std::error::Error>> {
    // 解析エラー（重複行）では何も残らない。
    let db = Db::open_in_memory()?;
    let bad_csv = "date,base,quote,kind,numerator,denominator\n\
                   2026-12-23,USD,JPY,ttm,16187,100\n\
                   2026-12-23,USD,JPY,ttm,16187,100\n";
    let error = db.import_fx_rates_csv(bad_csv, &meta("mufg")).unwrap_err();
    assert!(matches!(
        error,
        StoreError::Fx(FxError::Csv { line: 3, .. })
    ));
    assert_eq!(db.with_conn(list_rates)?.len(), 0);

    // 不正な source では何も残らない。
    let valid_csv = "date,base,quote,kind,numerator,denominator\n\
                     2026-12-23,USD,JPY,ttm,16187,100\n";
    let error = db
        .import_fx_rates_csv(valid_csv, &meta("MUFG"))
        .unwrap_err();
    assert!(matches!(error, StoreError::Fx(FxError::InvalidSource(_))));
    assert_eq!(db.with_conn(list_rates)?.len(), 0);

    // 既存行と衝突したら 1 行目も含めてロールバックされる。
    let db = Db::open_in_memory()?;
    db.with_conn(|conn| insert_rate(conn, &rate("2026-12-23", RateKind::Ttm, 16_187, "mufg")))?;
    let conflict_csv = "date,base,quote,kind,numerator,denominator\n\
                        2026-12-24,USD,JPY,ttm,16000,100\n\
                        2026-12-23,USD,JPY,ttm,16000,100\n";
    let error = db
        .import_fx_rates_csv(conflict_csv, &meta("mufg"))
        .unwrap_err();
    assert!(matches!(error, StoreError::RateConflict { .. }));
    let rates = db.with_conn(list_rates)?;
    assert_eq!(rates.len(), 1);
    assert_eq!(rates[0].rate_date, date("2026-12-23"));
    assert_eq!(rates[0].numerator, 16_187);
    Ok(())
}
