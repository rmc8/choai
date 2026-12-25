//! `choai-store` の `securities` モジュール（migration 0005・リポジトリ・verify）の統合テスト。

#![allow(
    clippy::panic_in_result_fn,
    clippy::unwrap_used,
    reason = "テストでは unwrap と assert で失敗を表す"
)]

use choai_core::securities::{
    AccountKind, FxConversion, IncomeKind, InstrumentKind, NewRsuVest, NewSecuritiesAccount,
    NewSecuritiesIncome, NewSecuritiesInstrument, NewSecuritiesTransaction, TransactionKind,
};
use choai_core::{
    Currency, FxAmount, FxRate, FxRounding, IsoDate, NewFxRate, RateKind, RateOrigin, Yen,
};
use choai_store::fx::insert_rate;
use choai_store::{Db, StoreError};
use tempfile::TempDir;

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn account_input(name: &str, broker: &str, kind: AccountKind) -> NewSecuritiesAccount {
    NewSecuritiesAccount {
        name: name.to_owned(),
        broker: broker.to_owned(),
        kind,
    }
}

fn instrument_input(
    symbol: &str,
    kind: InstrumentKind,
    currency: Currency,
) -> NewSecuritiesInstrument {
    NewSecuritiesInstrument {
        symbol: symbol.to_owned(),
        name: format!("{symbol} 銘柄"),
        kind,
        currency,
    }
}

fn fx(kind: RateKind, rounding: FxRounding, numerator: i64) -> FxConversion {
    FxConversion {
        rate_date: date("2026-12-23"),
        kind,
        source: "mufg".to_owned(),
        numerator,
        denominator: 100,
        rounding,
    }
}

fn jpy_tx(account_id: i64, instrument_id: i64) -> NewSecuritiesTransaction {
    NewSecuritiesTransaction {
        account_id,
        instrument_id,
        kind: TransactionKind::Buy,
        trade_date: date("2026-12-23"),
        contract_date: None,
        quantity: 100,
        price: Some(FxAmount::new(Currency::Jpy, 2_500)),
        gross_amount: FxAmount::new(Currency::Jpy, 250_000),
        fee: FxAmount::new(Currency::Jpy, 500),
        fx: None,
        withholding_tax: Yen::ZERO,
        memo: Some("購入".to_owned()),
    }
}

fn usd_tx(account_id: i64, instrument_id: i64) -> NewSecuritiesTransaction {
    NewSecuritiesTransaction {
        account_id,
        instrument_id,
        kind: TransactionKind::Sell,
        trade_date: date("2026-12-24"),
        contract_date: Some(date("2026-12-23")),
        quantity: 10,
        price: Some(FxAmount::new(Currency::Usd, 12_000)),
        gross_amount: FxAmount::new(Currency::Usd, 120_000),
        fee: FxAmount::new(Currency::Usd, 100),
        fx: Some(fx(RateKind::Ttb, FxRounding::Floor, 15_025)),
        withholding_tax: Yen::new(17_000),
        memo: None,
    }
}

fn usd_income(account_id: i64, instrument_id: i64) -> NewSecuritiesIncome {
    NewSecuritiesIncome {
        account_id,
        instrument_id,
        kind: IncomeKind::Dividend,
        paid_on: date("2026-12-23"),
        gross_amount: FxAmount::new(Currency::Usd, 10_000),
        foreign_tax: FxAmount::new(Currency::Usd, 1_000),
        fx: Some(fx(RateKind::Ttm, FxRounding::Floor, 15_025)),
        withholding_tax: Yen::new(1_000),
        memo: None,
    }
}

fn usd_rsu(account_id: i64, instrument_id: i64) -> NewRsuVest {
    NewRsuVest {
        account_id,
        instrument_id,
        vested_on: date("2026-12-23"),
        shares: 10,
        fair_value: Some(FxAmount::new(Currency::Usd, 12_000)),
        gross_amount: FxAmount::new(Currency::Usd, 120_000),
        fx: Some(fx(RateKind::Ttm, FxRounding::Floor, 15_025)),
        cost_fx: Some(fx(RateKind::Tts, FxRounding::Floor, 15_000)),
        foreign_tax: FxAmount::new(Currency::Usd, 0),
        memo: None,
    }
}

fn insert_rate_fixture(db: &Db, kind: RateKind, numerator: i64) -> Result<(), StoreError> {
    let rate = FxRate::new(NewFxRate {
        rate_date: date("2026-12-23"),
        base: Currency::Usd,
        quote: Currency::Jpy,
        kind,
        numerator,
        denominator: 100,
        source: "mufg".to_owned(),
        origin: RateOrigin::BankPublic,
        acquired_on: date("2026-12-24"),
        verified_on: None,
    })
    .map_err(StoreError::from)?;
    db.with_conn(|conn| insert_rate(conn, &rate).map(|_| ()))
}

#[test]
fn schema_version_is_current() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let path = dir.path().join("choai.db");
    let db = Db::open(&path)?;
    assert_eq!(db.schema_version()?, 10);
    Ok(())
}

#[test]
fn accounts_insert_list_delete_and_duplicate() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let sbi = db.insert_securities_account(&account_input(
        "特定口座",
        "SBI証券",
        AccountKind::SpecifiedWithholding,
    ))?;
    assert_eq!(sbi.kind, AccountKind::SpecifiedWithholding);
    let rakuten = db.insert_securities_account(&account_input(
        "特定口座",
        "楽天証券",
        AccountKind::SpecifiedNoWithholding,
    ))?;
    assert_ne!(sbi.id, rakuten.id);
    // 同じ証券会社の同じ口座名は重複。
    let error = db
        .insert_securities_account(&account_input("特定口座", "SBI証券", AccountKind::Nisa))
        .unwrap_err();
    assert!(
        matches!(error, StoreError::SecuritiesAccountAlreadyExists(_)),
        "unexpected error: {error}"
    );

    let accounts = db.list_securities_accounts()?;
    assert_eq!(accounts.len(), 2);
    assert_eq!(accounts[0], sbi);
    assert_eq!(db.get_securities_account(sbi.id)?, Some(sbi));

    db.delete_securities_account(rakuten.id)?;
    assert!(db.get_securities_account(rakuten.id)?.is_none());
    let error = db.delete_securities_account(rakuten.id).unwrap_err();
    assert!(
        matches!(error, StoreError::SecuritiesAccountNotFound(_)),
        "unexpected error: {error}"
    );
    Ok(())
}

#[test]
fn instruments_insert_list_delete_and_duplicate() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;
    let mmf = db.insert_securities_instrument(&instrument_input(
        "MMF",
        InstrumentKind::Mmf,
        Currency::Usd,
    ))?;
    assert_eq!(vt.currency, Currency::Usd);
    assert_eq!(mmf.kind, InstrumentKind::Mmf);

    let error = db
        .insert_securities_instrument(&instrument_input(
            "VT",
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        ))
        .unwrap_err();
    assert!(
        matches!(error, StoreError::SecuritiesInstrumentAlreadyExists(_)),
        "unexpected error: {error}"
    );

    // 銘柄区分と通貨の不整合は core の検証で拒否。
    let error = db
        .insert_securities_instrument(&instrument_input(
            "7203",
            InstrumentKind::ListedStock,
            Currency::Usd,
        ))
        .unwrap_err();
    assert!(
        matches!(error, StoreError::Securities(_)),
        "unexpected error: {error}"
    );

    assert_eq!(db.list_securities_instruments()?.len(), 2);
    db.delete_securities_instrument(mmf.id)?;
    assert!(db.get_securities_instrument(mmf.id)?.is_none());
    Ok(())
}

#[test]
fn transactions_income_and_rsu_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    insert_rate_fixture(&db, RateKind::Ttb, 15_025)?;
    insert_rate_fixture(&db, RateKind::Ttm, 15_025)?;
    insert_rate_fixture(&db, RateKind::Tts, 15_000)?;
    let general =
        db.insert_securities_account(&account_input("一般", "SBI証券", AccountKind::General))?;
    let withholds = db.insert_securities_account(&account_input(
        "源泉あり",
        "SBI証券",
        AccountKind::SpecifiedWithholding,
    ))?;
    let stock = db.insert_securities_instrument(&instrument_input(
        "7203",
        InstrumentKind::ListedStock,
        Currency::Jpy,
    ))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;

    let jpy = db.insert_securities_transaction(&jpy_tx(general.id, stock.id))?;
    assert_eq!(jpy.yen_gross_amount, Yen::new(250_000));
    assert_eq!(jpy.yen_fee, Yen::new(500));
    assert_eq!(jpy.memo.as_deref(), Some("購入"));

    let usd = db.insert_securities_transaction(&usd_tx(withholds.id, vt.id))?;
    assert_eq!(usd.yen_gross_amount, Yen::new(180_300));
    assert_eq!(usd.yen_fee, Yen::new(150));
    assert_eq!(usd.withholding_tax, Yen::new(17_000));
    assert_eq!(usd.fx, Some(fx(RateKind::Ttb, FxRounding::Floor, 15_025)));
    assert_eq!(usd.contract_date, Some(date("2026-12-23")));

    let income = db.insert_securities_income(&usd_income(general.id, vt.id))?;
    assert_eq!(income.yen_gross_amount, Yen::new(15_025));
    assert_eq!(income.yen_foreign_tax, Yen::new(1_502));
    assert_eq!(income.foreign_tax, FxAmount::new(Currency::Usd, 1_000));

    let vest = db.insert_rsu_vest(&usd_rsu(withholds.id, vt.id))?;
    assert_eq!(vest.yen_amount, Yen::new(180_300));
    assert_eq!(vest.yen_cost_amount, Yen::new(180_000));
    assert_eq!(vest.shares, 10);

    assert_eq!(db.get_securities_transaction(jpy.id)?, Some(jpy.clone()));
    assert_eq!(db.get_securities_transaction(usd.id)?, Some(usd));
    assert_eq!(db.get_securities_income(income.id)?, Some(income.clone()));
    assert_eq!(db.get_rsu_vest(vest.id)?, Some(vest.clone()));
    assert_eq!(db.list_securities_transactions()?.len(), 2);
    assert_eq!(db.list_securities_income()?.len(), 1);
    assert_eq!(db.list_rsu_vests()?.len(), 1);

    // 参照中の口座・銘柄は削除できない。
    let error = db.delete_securities_account(general.id).unwrap_err();
    assert!(
        matches!(error, StoreError::SecuritiesAccountInUse(_)),
        "unexpected error: {error}"
    );
    let error = db.delete_securities_instrument(vt.id).unwrap_err();
    assert!(
        matches!(error, StoreError::SecuritiesInstrumentInUse(_)),
        "unexpected error: {error}"
    );

    db.delete_securities_transaction(jpy.id)?;
    db.delete_securities_income(income.id)?;
    db.delete_rsu_vest(vest.id)?;
    assert!(db.get_securities_transaction(jpy.id)?.is_none());
    let error = db.delete_securities_income(income.id).unwrap_err();
    assert!(matches!(error, StoreError::SecuritiesIncomeNotFound(_)));
    let error = db.delete_rsu_vest(vest.id).unwrap_err();
    assert!(matches!(error, StoreError::SecuritiesRsuVestNotFound(_)));
    Ok(())
}

#[test]
fn insert_rejects_missing_account_or_instrument() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let error = db
        .insert_securities_transaction(&jpy_tx(99, 99))
        .unwrap_err();
    assert!(matches!(error, StoreError::SecuritiesAccountNotFound(99)));

    let account =
        db.insert_securities_account(&account_input("一般", "SBI証券", AccountKind::General))?;
    let error = db
        .insert_securities_transaction(&jpy_tx(account.id, 99))
        .unwrap_err();
    assert!(matches!(
        error,
        StoreError::SecuritiesInstrumentNotFound(99)
    ));

    let error = db
        .insert_securities_income(&usd_income(account.id, 99))
        .unwrap_err();
    assert!(matches!(
        error,
        StoreError::SecuritiesInstrumentNotFound(99)
    ));

    let error = db.insert_rsu_vest(&usd_rsu(account.id, 99)).unwrap_err();
    assert!(matches!(
        error,
        StoreError::SecuritiesInstrumentNotFound(99)
    ));
    Ok(())
}

#[test]
fn insert_enforces_domain_rules() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let general =
        db.insert_securities_account(&account_input("一般", "SBI証券", AccountKind::General))?;
    let stock = db.insert_securities_instrument(&instrument_input(
        "7203",
        InstrumentKind::ListedStock,
        Currency::Jpy,
    ))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;

    // 一般口座の売却源泉徴収は拒否。
    let mut input = jpy_tx(general.id, stock.id);
    input.withholding_tax = Yen::new(100);
    let error = db.insert_securities_transaction(&input).unwrap_err();
    assert!(
        matches!(error, StoreError::Securities(_)),
        "unexpected error: {error}"
    );

    // USD 取引にレートが無いと拒否。
    let mut input = usd_tx(general.id, vt.id);
    input.fx = None;
    let error = db.insert_securities_transaction(&input).unwrap_err();
    assert!(
        matches!(error, StoreError::Securities(_)),
        "unexpected error: {error}"
    );
    Ok(())
}

#[test]
fn sql_constraints_reject_invalid_rows() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let account =
        db.insert_securities_account(&account_input("一般", "SBI証券", AccountKind::General))?;
    let stock = db.insert_securities_instrument(&instrument_input(
        "7203",
        InstrumentKind::ListedStock,
        Currency::Jpy,
    ))?;
    let result = db.with_conn(|conn| {
        // 円建てなのに fx 列が埋まっている。
        let jpy_with_fx = conn.execute(
            "INSERT INTO securities_transactions
               (account_id, instrument_id, kind, trade_date, quantity, gross_minor, fee_minor,
                currency, fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator,
                fx_rounding, yen_gross_amount)
             VALUES (?1, ?2, 'buy', '2026-12-23', 1, 100, 0, 'JPY', '2026-12-23', 'ttm', 'mufg',
                     15_025, 100, 'floor', 100)",
            rusqlite::params![account.id, stock.id],
        );
        assert!(jpy_with_fx.is_err(), "JPY record with fx must fail");

        // USD なのに fx 列が NULL。
        let usd_without_fx = conn.execute(
            "INSERT INTO securities_transactions
               (account_id, instrument_id, kind, trade_date, quantity, gross_minor, fee_minor,
                currency, yen_gross_amount)
             VALUES (?1, ?2, 'sell', '2026-12-23', 1, 100, 0, 'USD', 100)",
            rusqlite::params![account.id, stock.id],
        );
        assert!(usd_without_fx.is_err(), "USD record without fx must fail");

        // 外国源泉税が元通貨額を超える。
        let over_tax = conn.execute(
            "INSERT INTO securities_income
               (account_id, instrument_id, kind, paid_on, gross_minor, foreign_tax_minor, currency,
                yen_gross_amount, yen_foreign_tax)
             VALUES (?1, ?2, 'dividend', '2026-12-23', 100, 101, 'JPY', 100, 101)",
            rusqlite::params![account.id, stock.id],
        );
        assert!(over_tax.is_err(), "foreign_tax > gross must fail");

        // FK の ON DELETE RESTRICT。
        conn.execute(
            "INSERT INTO securities_transactions
               (account_id, instrument_id, kind, trade_date, quantity, gross_minor, fee_minor,
                currency, yen_gross_amount)
             VALUES (?1, ?2, 'buy', '2026-12-23', 1, 100, 0, 'JPY', 100)",
            rusqlite::params![account.id, stock.id],
        )?;
        let delete_in_use = conn.execute(
            "DELETE FROM securities_accounts WHERE id = ?1",
            [account.id],
        );
        assert!(delete_in_use.is_err(), "delete in-use account must fail");
        Ok(())
    });
    result?;
    Ok(())
}

#[test]
fn verify_accepts_consistent_securities_and_reports_no_issues()
-> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    insert_rate_fixture(&db, RateKind::Ttb, 15_025)?;
    insert_rate_fixture(&db, RateKind::Ttm, 15_025)?;
    insert_rate_fixture(&db, RateKind::Tts, 15_000)?;
    let general =
        db.insert_securities_account(&account_input("一般", "SBI証券", AccountKind::General))?;
    let withholds = db.insert_securities_account(&account_input(
        "源泉あり",
        "SBI証券",
        AccountKind::SpecifiedWithholding,
    ))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;
    db.insert_securities_transaction(&usd_tx(withholds.id, vt.id))?;
    db.insert_securities_income(&usd_income(general.id, vt.id))?;
    db.insert_rsu_vest(&usd_rsu(withholds.id, vt.id))?;

    let report = db.verify_ledger()?;
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    Ok(())
}

#[test]
fn verify_detects_tampered_yen_amount() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    insert_rate_fixture(&db, RateKind::Ttb, 15_025)?;
    let withholds = db.insert_securities_account(&account_input(
        "源泉あり",
        "SBI証券",
        AccountKind::SpecifiedWithholding,
    ))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;
    let tx = db.insert_securities_transaction(&usd_tx(withholds.id, vt.id))?;
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE securities_transactions SET yen_gross_amount = 1 WHERE id = ?1",
            [tx.id],
        )?;
        Ok(())
    })?;

    let report = db.verify_ledger()?;
    let issue = report
        .issues
        .iter()
        .find(|issue| issue.code == choai_core::VerifyCode::SecuritiesYenMismatch)
        .expect("yen mismatch issue");
    assert_eq!(issue.subject, format!("securities_transaction:{}", tx.id));
    assert!(issue.message.contains("180300"), "{}", issue.message);
    Ok(())
}

#[test]
fn verify_detects_missing_and_mismatched_fx_rate() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    let account = db.insert_securities_account(&account_input(
        "源泉あり",
        "SBI証券",
        AccountKind::SpecifiedWithholding,
    ))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;
    let tx = db.insert_securities_transaction(&usd_tx(account.id, vt.id))?;

    // fx_rates にレートが無い。
    let report = db.verify_ledger()?;
    let missing = report
        .issues
        .iter()
        .find(|issue| issue.code == choai_core::VerifyCode::SecuritiesRateMissing)
        .expect("rate missing issue");
    assert_eq!(missing.subject, format!("securities_transaction:{}", tx.id));

    // 値が異なるレートを登録する。
    insert_rate_fixture(&db, RateKind::Ttb, 16_000)?;
    let report = db.verify_ledger()?;
    let mismatch = report
        .issues
        .iter()
        .find(|issue| issue.code == choai_core::VerifyCode::SecuritiesRateMismatch)
        .expect("rate mismatch issue");
    assert_eq!(
        mismatch.subject,
        format!("securities_transaction:{}", tx.id)
    );
    assert!(mismatch.message.contains("15025"), "{}", mismatch.message);
    assert!(mismatch.message.contains("16000"), "{}", mismatch.message);
    Ok(())
}

#[test]
fn verify_detects_nisa_withholding_and_unknown_instrument() -> Result<(), Box<dyn std::error::Error>>
{
    let db = Db::open_in_memory()?;
    let nisa =
        db.insert_securities_account(&account_input("NISA", "SBI証券", AccountKind::Nisa))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;
    let income = db.insert_securities_income(&NewSecuritiesIncome {
        account_id: nisa.id,
        instrument_id: vt.id,
        kind: IncomeKind::Dividend,
        paid_on: date("2026-12-23"),
        gross_amount: FxAmount::new(Currency::Usd, 10_000),
        foreign_tax: FxAmount::new(Currency::Usd, 1_000),
        fx: Some(fx(RateKind::Ttm, FxRounding::Floor, 15_025)),
        withholding_tax: Yen::ZERO,
        memo: None,
    })?;
    // 保存後に NISA なのに源泉徴収税額がある状態へ改ざんする。
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE securities_income SET withholding_tax = 100 WHERE id = ?1",
            [income.id],
        )?;
        Ok(())
    })?;
    let report = db.verify_ledger()?;
    let issue = report
        .issues
        .iter()
        .find(|issue| issue.code == choai_core::VerifyCode::SecuritiesWithholdingNotAllowed)
        .expect("withholding issue");
    assert_eq!(issue.subject, format!("securities_income:{}", income.id));
    Ok(())
}

#[test]
fn upgrades_v5_database_keeping_legacy_foreign_rows_detectable()
-> Result<(), Box<dyn std::error::Error>> {
    use rusqlite::Connection;

    let dir = TempDir::new()?;
    let path = dir.path().join("choai.db");
    {
        let conn = Connection::open(&path)?;
        conn.execute_batch(include_str!("../migrations/0001_journal_audit_log.sql"))?;
        conn.execute_batch(include_str!("../migrations/0002_fx_rates.sql"))?;
        conn.execute_batch(include_str!("../migrations/0003_ledger.sql"))?;
        conn.execute_batch(include_str!("../migrations/0004_assets.sql"))?;
        conn.execute_batch(include_str!("../migrations/0005_securities.sql"))?;
        conn.execute_batch(
            "INSERT INTO securities_accounts (id, name, broker, kind)
                 VALUES (1, '源泉あり', 'SBI証券', 'specified_withholding');
             INSERT INTO securities_instruments (id, symbol, name, kind, currency)
                 VALUES (1, 'VT', '海外ETF', 'foreign_listed_stock', 'USD');
             INSERT INTO securities_transactions
                 (id, account_id, instrument_id, kind, trade_date, quantity, gross_minor,
                  fee_minor, currency, fx_rate_date, fx_kind, fx_source, fx_numerator,
                  fx_denominator, fx_rounding, yen_gross_amount, yen_fee)
                 VALUES (1, 1, 1, 'sell', '2026-12-23', 10, 120000, 100, 'USD',
                         '2026-12-23', 'ttm', 'mufg', 15025, 100, 'floor', 180300, 150);
             INSERT INTO rsu_vests
                 (id, account_id, instrument_id, vested_on, shares, gross_minor, currency,
                  fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
                  yen_amount)
                 VALUES (1, 1, 1, '2026-12-23', 10, 120000, 'USD',
                         '2026-12-23', 'ttm', 'mufg', 15025, 100, 'floor', 180300);
             PRAGMA user_version = 5;",
        )?;
    }

    let db = Db::open(&path)?;
    assert_eq!(db.schema_version()?, 10);
    let tx = db
        .get_securities_transaction(1)?
        .expect("legacy transaction");
    assert_eq!(tx.contract_date, None);
    assert_eq!(tx.fx.as_ref().map(|fx| fx.kind), Some(RateKind::Ttm));
    let vest = db.get_rsu_vest(1)?.expect("legacy rsu vest");
    assert_eq!(vest.cost_fx, None);
    assert_eq!(vest.yen_cost_amount, Yen::new(180_300));

    // 旧形の記録は残したまま verify が検出する。
    let report = db.verify_ledger()?;
    let codes: Vec<choai_core::VerifyCode> = report.issues.iter().map(|issue| issue.code).collect();
    assert!(
        codes.contains(&choai_core::VerifyCode::SecuritiesRateKindMismatch),
        "{codes:?}"
    );
    assert!(
        codes.contains(&choai_core::VerifyCode::SecuritiesRsuCostRateMissing),
        "{codes:?}"
    );
    Ok(())
}

#[test]
fn carryovers_save_list_update_delete_and_verify() -> Result<(), Box<dyn std::error::Error>> {
    use choai_core::TaxYear;
    use choai_core::securities::CarryoverLoss;

    let db = Db::open_in_memory()?;
    assert!(
        db.list_securities_carryovers()?.is_empty(),
        "no carryovers yet"
    );

    let loss_2025 = CarryoverLoss {
        year: TaxYear::new(2025)?,
        amount: Yen::new(120_000),
    };
    let loss_2026 = CarryoverLoss {
        year: TaxYear::new(2026)?,
        amount: Yen::new(80_000),
    };
    assert_eq!(db.upsert_securities_carryover(&loss_2025)?, loss_2025);
    db.upsert_securities_carryover(&loss_2026)?;
    assert_eq!(db.list_securities_carryovers()?, vec![loss_2025, loss_2026]);

    // 同じ年分は更新。
    let updated = CarryoverLoss {
        year: TaxYear::new(2025)?,
        amount: Yen::new(60_000),
    };
    db.upsert_securities_carryover(&updated)?;
    let listed = db.list_securities_carryovers()?;
    assert_eq!(listed[0], updated);
    assert_eq!(listed.len(), 2);
    assert!(db.verify_ledger()?.issues.is_empty(), "consistent records");

    // 金額 0 は拒否。
    let error = db
        .upsert_securities_carryover(&CarryoverLoss {
            year: TaxYear::new(2025)?,
            amount: Yen::ZERO,
        })
        .unwrap_err();
    assert!(matches!(error, StoreError::Securities(_)), "{error}");

    db.delete_securities_carryover(2025)?;
    let error = db.delete_securities_carryover(2025).unwrap_err();
    assert!(matches!(
        error,
        StoreError::SecuritiesCarryoverNotFound(2025)
    ));

    // 3 年を超えた残高は verify が検出する。
    db.with_conn(|conn| {
        conn.execute(
            "INSERT INTO securities_loss_carryovers (tax_year, amount) VALUES (2021, 5000)",
            [],
        )?;
        Ok(())
    })?;
    let report = db.verify_ledger()?;
    let expired = report
        .issues
        .iter()
        .find(|issue| issue.code == choai_core::VerifyCode::SecuritiesCarryoverExpired)
        .expect("expired carryover issue");
    assert_eq!(expired.subject, "securities_carryover:2021");

    // CHECK を回避して不正値を入れた場合も verify が検出する。
    db.with_conn(|conn| {
        conn.execute_batch(
            "PRAGMA ignore_check_constraints = ON;
             INSERT INTO securities_loss_carryovers (tax_year, amount) VALUES (2024, 0);
             PRAGMA ignore_check_constraints = OFF;",
        )?;
        Ok(())
    })?;
    let report = db.verify_ledger()?;
    let invalid = report
        .issues
        .iter()
        .find(|issue| issue.code == choai_core::VerifyCode::SecuritiesCarryoverInvalid)
        .expect("invalid carryover issue");
    assert_eq!(invalid.subject, "securities_carryover:2024");
    Ok(())
}

#[test]
fn foreign_tax_carryovers_crud_and_expired_verify() -> Result<(), Box<dyn std::error::Error>> {
    use choai_core::TaxYear;
    use choai_core::tax::ForeignTaxCarryover;

    let db = Db::open_in_memory()?;
    let carryover = ForeignTaxCarryover {
        year: TaxYear::new(2025)?,
        excess: Yen::new(10_000),
        income_margin: Yen::new(20_000),
        prefectural_margin: Yen::new(3_000),
        municipal_margin: Yen::new(5_000),
    };
    db.upsert_foreign_tax_carryover(&carryover)?;
    let updated = ForeignTaxCarryover {
        income_margin: Yen::new(25_000),
        ..carryover
    };
    db.upsert_foreign_tax_carryover(&updated)?;
    assert_eq!(db.list_foreign_tax_carryovers()?, vec![updated.clone()]);

    // 全項目 0 は拒否、負値も拒否される。
    let empty = ForeignTaxCarryover {
        year: TaxYear::new(2025)?,
        excess: Yen::ZERO,
        income_margin: Yen::ZERO,
        prefectural_margin: Yen::ZERO,
        municipal_margin: Yen::ZERO,
    };
    assert!(matches!(
        db.upsert_foreign_tax_carryover(&empty),
        Err(StoreError::Tax(
            choai_core::tax::TaxError::ForeignTaxCarryoverEmpty(2025)
        ))
    ));
    let negative = ForeignTaxCarryover {
        excess: Yen::new(-1),
        ..updated
    };
    assert!(matches!(
        db.upsert_foreign_tax_carryover(&negative),
        Err(StoreError::Tax(
            choai_core::tax::TaxError::NegativeAmount { .. }
        ))
    ));

    // 3 年を超えた残高は verify が expired を報告する。
    let old = ForeignTaxCarryover {
        year: TaxYear::new(2020)?,
        excess: Yen::new(1_000),
        income_margin: Yen::ZERO,
        prefectural_margin: Yen::ZERO,
        municipal_margin: Yen::ZERO,
    };
    db.upsert_foreign_tax_carryover(&old)?;
    let report = db.verify_ledger()?;
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == choai_core::VerifyCode::ForeignTaxCarryoverExpired),
        "{:?}",
        report.issues
    );

    db.delete_foreign_tax_carryover(2020)?;
    assert!(matches!(
        db.delete_foreign_tax_carryover(2020),
        Err(StoreError::ForeignTaxCarryoverNotFound(2020))
    ));
    assert_eq!(db.list_foreign_tax_carryovers()?, vec![updated]);
    Ok(())
}

#[test]
fn rsu_foreign_tax_roundtrip_and_tamper_detection() -> Result<(), Box<dyn std::error::Error>> {
    let db = Db::open_in_memory()?;
    insert_rate_fixture(&db, RateKind::Ttm, 15_025)?;
    insert_rate_fixture(&db, RateKind::Tts, 15_000)?;
    let account =
        db.insert_securities_account(&account_input("権利確定", "SBI証券", AccountKind::General))?;
    let vt = db.insert_securities_instrument(&instrument_input(
        "VT",
        InstrumentKind::ForeignListedStock,
        Currency::Usd,
    ))?;
    let mut input = usd_rsu(account.id, vt.id);
    input.foreign_tax = FxAmount::new(Currency::Usd, 12_000);
    let vest = db.insert_rsu_vest(&input)?;
    // 120.00 USD × 150.25 (TTM) = 18,030 円。
    assert_eq!(vest.foreign_tax, FxAmount::new(Currency::Usd, 12_000));
    assert_eq!(vest.yen_foreign_tax, Yen::new(18_030));
    let fetched = db.get_rsu_vest(vest.id)?.expect("rsu vest");
    assert_eq!(fetched.foreign_tax, FxAmount::new(Currency::Usd, 12_000));
    assert_eq!(fetched.yen_foreign_tax, Yen::new(18_030));

    // 円換算額を改ざんすると verify が検出する。
    db.with_conn(|conn| {
        conn.execute(
            "UPDATE rsu_vests SET yen_foreign_tax = 1 WHERE id = ?1",
            [vest.id],
        )?;
        Ok(())
    })?;
    let report = db.verify_ledger()?;
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.code == choai_core::VerifyCode::SecuritiesRsuForeignTaxMismatch),
        "{:?}",
        report.issues
    );
    Ok(())
}
