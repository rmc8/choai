//! MCP ツールの統合テスト（インメモリ DB、ツールハンドラを直接呼ぶ）。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]
#![allow(
    clippy::too_many_lines,
    reason = "1 テストで 1 系統のツールを通して確認する"
)]
#![allow(
    clippy::unreadable_literal,
    reason = "金額・数量のテスト値は桁区切りより桁数の把握を優先する"
)]

use std::sync::Arc;

use choai_core::securities::{
    AccountKind, CarryoverLoss, IncomeKind, InstrumentKind, ListedSecuritiesTaxInput,
    NewSecuritiesAccount, NewSecuritiesIncome, NewSecuritiesInstrument, NewSecuritiesTransaction,
    TransactionKind, calculate_listed_securities_tax,
};
use choai_core::tax::{
    ForeignTaxCreditInput, IncomeTaxInput, calculate_foreign_tax_credit, calculate_income_tax,
};
use choai_core::{
    Account, AccountCategory, Currency, FxAmount, FxRate, IsoDate, NewFxRate, NewJournal, RateKind,
    RateOrigin, TaxYear, Yen,
};
use choai_mcp::ChoaiServer;
use choai_mcp::dto::{
    AddJournalArgs, DepreciationScheduleArgs, FiscalYearArgs, ForeignTaxCreditArgs,
    GeneralLedgerArgs, GetImportSourceArgs, IncomeTaxArgs, LookupFxRateArgs, PreviewJournalArgs,
    SearchJournalsArgs, SecuritiesTaxArgs,
};
use choai_store::Db;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

type ToolResult = Result<CallToolResult, CallToolResult>;

fn iso(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn args<T: DeserializeOwned>(value: Value) -> Parameters<T> {
    Parameters(serde_json::from_value(value).unwrap())
}

fn setup() -> (Arc<Db>, ChoaiServer) {
    let db = Arc::new(Db::open_in_memory().unwrap());
    db.create_fiscal_year(TaxYear::new(2025).unwrap()).unwrap();
    for (code, name, category) in [
        ("1111", "普通預金", AccountCategory::Asset),
        ("2111", "買掛金", AccountCategory::Liability),
        ("3111", "元入金", AccountCategory::Equity),
        ("4111", "売上", AccountCategory::Revenue),
        ("5211", "消耗品費", AccountCategory::Expense),
    ] {
        db.insert_account(&Account::new(code, name, category).unwrap())
            .unwrap();
    }
    let server = ChoaiServer::new(Arc::clone(&db));
    (db, server)
}

fn journal_input() -> NewJournal {
    NewJournal {
        date: iso("2025-01-10"),
        description: "文房具を購入".to_owned(),
        counterparty: Some("文房具店".to_owned()),
        source: "manual".to_owned(),
        lines: vec![
            choai_core::JournalLine {
                side: choai_core::Side::Debit,
                account_code: "5211".to_owned(),
                amount: Yen::new(1000),
                tax_category: choai_core::TaxCategory::OutOfScope,
            },
            choai_core::JournalLine {
                side: choai_core::Side::Credit,
                account_code: "1111".to_owned(),
                amount: Yen::new(1000),
                tax_category: choai_core::TaxCategory::OutOfScope,
            },
        ],
    }
}

fn structured(result: ToolResult) -> Value {
    match result {
        Ok(output) => {
            assert_ne!(output.is_error, Some(true), "unexpected tool error");
            output.structured_content.unwrap()
        }
        Err(output) => panic!("tool returned error: {:?}", output.structured_content),
    }
}

fn structured_error(result: ToolResult) -> Value {
    match result {
        Ok(output) => {
            assert_eq!(output.is_error, Some(true), "expected tool error");
            output.structured_content.unwrap()
        }
        Err(output) => output.structured_content.unwrap(),
    }
}

fn assert_envelope(envelope: &Value) {
    assert!(
        envelope.get("result").is_some(),
        "missing result: {envelope}"
    );
    assert!(
        envelope["assumptions"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "missing assumptions: {envelope}"
    );
    assert!(
        envelope["sources"].is_array(),
        "missing sources: {envelope}"
    );
    assert!(
        envelope["disclaimer"]
            .as_str()
            .is_some_and(|text| !text.is_empty()),
        "missing disclaimer: {envelope}"
    );
}

#[test]
fn tool_list_exposes_only_allowed_tools() {
    let (_db, server) = setup();
    let mut names = server.tool_names();
    names.sort();
    let expected = [
        "add_journal",
        "balance_sheet",
        "calc_foreign_tax_credit",
        "calc_income_tax",
        "calc_securities_tax",
        "depreciation_schedule",
        "general_ledger",
        "get_fiscal_years",
        "get_import_source",
        "journal_book",
        "list_accounts",
        "list_fixed_assets",
        "list_import_sources",
        "lookup_fx_rate",
        "preview_journal",
        "profit_and_loss",
        "search_journals",
        "securities_ledger",
        "trial_balance",
        "verify_ledger",
    ];
    assert_eq!(names, expected, "tool list changed");
    for forbidden in [
        "delete_journal",
        "update_journal",
        "delete_account",
        "close_fiscal_year",
        "post_depreciation",
        "import_csv_apply",
        "upsert_fx_rate",
    ] {
        assert!(
            !names.iter().any(|name| name == forbidden),
            "forbidden tool exposed: {forbidden}"
        );
    }
}

#[tokio::test]
async fn read_tools_return_envelopes() {
    let (db, server) = setup();
    db.create_journal(&journal_input()).unwrap();

    let years = structured(server.get_fiscal_years().await);
    assert_envelope(&years);
    assert_eq!(years["result"][0]["year"], json!(2025));

    let accounts = structured(server.list_accounts().await);
    assert_envelope(&accounts);
    assert_eq!(accounts["result"].as_array().unwrap().len(), 5);

    let found = structured(
        server
            .search_journals(args::<SearchJournalsArgs>(json!({
                "fiscal_year": 2025,
                "query": "文房具"
            })))
            .await,
    );
    assert_envelope(&found);
    assert_eq!(found["result"]["total"], json!(1));
    assert_eq!(
        found["result"]["journals"][0]["description"],
        json!("文房具を購入")
    );
    assert_eq!(found["fiscal_year"], json!(2025));

    let none = structured(
        server
            .search_journals(args::<SearchJournalsArgs>(json!({
                "fiscal_year": 2025,
                "query": "該当なし"
            })))
            .await,
    );
    assert_eq!(none["result"]["total"], json!(0));

    let limited = structured(
        server
            .search_journals(args::<SearchJournalsArgs>(json!({
                "fiscal_year": 2025,
                "limit": 1
            })))
            .await,
    );
    assert_eq!(limited["result"]["journals"].as_array().unwrap().len(), 1);

    let trial = structured(
        server
            .trial_balance(args::<FiscalYearArgs>(json!({"fiscal_year": 2025})))
            .await,
    );
    assert_envelope(&trial);
    assert_eq!(trial["fiscal_year"], json!(2025));

    let pl = structured(
        server
            .profit_and_loss(args::<FiscalYearArgs>(json!({"fiscal_year": 2025})))
            .await,
    );
    assert_envelope(&pl);

    let bs = structured(
        server
            .balance_sheet(args::<FiscalYearArgs>(json!({"fiscal_year": 2025})))
            .await,
    );
    assert_envelope(&bs);

    let ledger = structured(
        server
            .general_ledger(args::<GeneralLedgerArgs>(json!({
                "fiscal_year": 2025,
                "account_code": "1111"
            })))
            .await,
    );
    assert_envelope(&ledger);

    let book = structured(
        server
            .journal_book(args::<FiscalYearArgs>(json!({"fiscal_year": 2025})))
            .await,
    );
    assert_envelope(&book);

    let assets = structured(server.list_fixed_assets().await);
    assert_envelope(&assets);
    assert_eq!(assets["result"], json!([]));

    let verified = structured(server.verify_ledger().await);
    assert_envelope(&verified);
    assert_eq!(verified["result"], json!({"issues": []}));

    let imports = structured(server.list_import_sources().await);
    assert_envelope(&imports);
    assert_eq!(imports["result"], json!([]));

    let securities = structured(server.securities_ledger().await);
    assert_envelope(&securities);
    assert_eq!(securities["result"]["accounts"], json!([]));
}

#[tokio::test]
async fn lookup_fx_rate_returns_selected_rate() {
    let (db, server) = setup();
    let rate = FxRate::new(NewFxRate {
        rate_date: iso("2025-05-30"),
        base: Currency::Usd,
        quote: Currency::Jpy,
        kind: RateKind::Ttm,
        numerator: 150,
        denominator: 1,
        source: "manual".to_owned(),
        origin: RateOrigin::Manual,
        acquired_on: iso("2025-05-30"),
        verified_on: None,
    })
    .unwrap();
    db.with_conn(|conn| choai_store::fx::insert_rate(conn, &rate).map(|_| ()))
        .unwrap();

    let found = structured(
        server
            .lookup_fx_rate(args::<LookupFxRateArgs>(json!({
                "date": "2025-06-02",
                "kind": "ttm",
                "source": "manual"
            })))
            .await,
    );
    assert_envelope(&found);
    assert_eq!(found["result"]["used_date"], json!("2025-05-30"));
    assert_eq!(found["result"]["requested_date"], json!("2025-06-02"));
    assert_eq!(found["result"]["shifted"], json!(true));
    assert_eq!(found["result"]["rate"]["numerator"], json!(150));
    assert_eq!(found["fiscal_year"], json!(2025));

    let error = structured_error(
        server
            .lookup_fx_rate(args::<LookupFxRateArgs>(json!({
                "date": "2025-06-02",
                "kind": "wat",
                "source": "manual"
            })))
            .await,
    );
    assert_eq!(error["error"]["code"], json!("validation_error"));
}

#[tokio::test]
async fn calc_income_tax_matches_core_and_envelope() {
    let (_db, server) = setup();
    let plain = structured(
        server
            .calc_income_tax(args::<IncomeTaxArgs>(json!({
                "tax_year": 2025,
                "salary_revenue": 5000000
            })))
            .await,
    );
    assert_envelope(&plain);
    assert!(
        plain["sources"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "calc sources must be non-empty"
    );
    assert_eq!(plain["fiscal_year"], json!(2025));
    let expected = calculate_income_tax(&IncomeTaxInput {
        tax_year: TaxYear::new(2025).unwrap(),
        salary_revenue: Yen::new(5000000),
        income_adjustment_eligible: false,
        business_revenue: Yen::ZERO,
        business_expenses: Yen::ZERO,
        blue_deduction: choai_core::tax::BlueDeduction::None,
        misc_income: Yen::ZERO,
        social_insurance: Yen::ZERO,
        small_business_mutual_aid: Yen::ZERO,
        life_insurance: choai_core::tax::LifeInsurancePaid {
            general_new: Yen::ZERO,
            general_old: Yen::ZERO,
            medical_care: Yen::ZERO,
            pension_new: Yen::ZERO,
            pension_old: Yen::ZERO,
        },
        dependent_under_23: false,
        earthquake_insurance: Yen::ZERO,
        old_long_term_insurance: Yen::ZERO,
        medical: choai_core::tax::MedicalExpenseInput {
            expenses: Yen::ZERO,
            reimbursed: Yen::ZERO,
            self_medication_expenses: Yen::ZERO,
            self_medication_eligible: false,
            method: choai_core::tax::MedicalMethod::Auto,
        },
        donations: Yen::ZERO,
        other_deductions: Yen::ZERO,
        withholding_tax: Yen::ZERO,
    })
    .unwrap();
    assert_eq!(plain["result"], serde_json::to_value(&expected).unwrap());

    // 証券サマリー・外税つきでも通る。
    let with_securities = structured(
        server
            .calc_income_tax(args::<IncomeTaxArgs>(json!({
                "tax_year": 2025,
                "salary_revenue": 6000000,
                "withholding_tax": 200000,
                "securities": {
                    "tax_year": 2025,
                    "rsu_salary_revenue": 1000000,
                    "general_dividends": {"domestic_stock": 500000, "fund_distribution": 100000, "foreign": 50000},
                    "separate_listed_gain_before": 1000000,
                    "separate_listed_gain_after": 1000000,
                    "separate_dividend_before": 300000,
                    "separate_dividend_after": 300000,
                    "separate_interest_before": 100000,
                    "separate_interest_after": 100000,
                    "reported_withholding_tax": 300000,
                    "foreign_tax_paid": 50000,
                    "foreign_source_income": 400000
                },
                "foreign_tax_credit": {
                    "rsu_foreign_income": 500000,
                    "rsu_foreign_tax_paid": 80000,
                    "local_tax_residence": "designated_city"
                },
                "foreign_tax_carryovers": [{
                    "year": 2024,
                    "excess": 100000,
                    "income_margin": 20000,
                    "prefectural_margin": 5000,
                    "municipal_margin": 5000
                }]
            })))
            .await,
    );
    assert_envelope(&with_securities);
    assert_eq!(with_securities["result"]["tax_year"], json!(2025));

    // 年分不正・未対応年分はツールエラー。
    let bad_year = structured_error(
        server
            .calc_income_tax(args::<IncomeTaxArgs>(json!({"tax_year": 0})))
            .await,
    );
    assert_eq!(bad_year["error"]["code"], json!("validation_error"));
    let unsupported = structured_error(
        server
            .calc_income_tax(args::<IncomeTaxArgs>(json!({"tax_year": 2024})))
            .await,
    );
    assert_eq!(unsupported["error"]["code"], json!("validation_error"));
}

#[tokio::test]
async fn calc_foreign_tax_credit_matches_core() {
    let (_db, server) = setup();
    let envelope = structured(
        server
            .calc_foreign_tax_credit(args::<ForeignTaxCreditArgs>(json!({
                "tax_year": 2025,
                "income_tax_before_credit": 500000,
                "reconstruction_tax_before_credit": 10500,
                "total_income_amount": 5000000,
                "foreign_income": 1000000,
                "foreign_tax_paid": 80000,
                "local_tax_residence": "designated_city",
                "carryovers": [{
                    "year": 2024,
                    "excess": 100000,
                    "income_margin": 20000,
                    "prefectural_margin": 5000,
                    "municipal_margin": 5000
                }]
            })))
            .await,
    );
    assert_envelope(&envelope);
    assert_eq!(envelope["fiscal_year"], json!(2025));
    assert!(
        envelope["sources"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "calc sources must be non-empty"
    );

    let carryovers = vec![choai_core::tax::ForeignTaxCarryover {
        year: TaxYear::new(2024).unwrap(),
        excess: Yen::new(100000),
        income_margin: Yen::new(20000),
        prefectural_margin: Yen::new(5000),
        municipal_margin: Yen::new(5000),
    }];
    let expected = calculate_foreign_tax_credit(&ForeignTaxCreditInput {
        tax_year: TaxYear::new(2025).unwrap(),
        income_tax_before_credit: Yen::new(500000),
        reconstruction_tax_before_credit: Yen::new(10500),
        total_income_amount: Yen::new(5000000),
        foreign_income: Yen::new(1000000),
        foreign_tax_paid: Yen::new(80000),
        local_tax_residence: choai_core::tax::LocalTaxResidence::DesignatedCity,
        carryovers: &carryovers,
    })
    .unwrap();
    assert_eq!(envelope["result"], serde_json::to_value(&expected).unwrap());
}

#[tokio::test]
async fn calc_securities_tax_matches_core() {
    let (db, server) = setup();
    let account = db
        .insert_securities_account(&NewSecuritiesAccount {
            name: "一般口座".to_owned(),
            broker: "SBI".to_owned(),
            kind: AccountKind::General,
        })
        .unwrap();
    let instrument = db
        .insert_securities_instrument(&NewSecuritiesInstrument {
            symbol: "7203".to_owned(),
            name: "トヨタ自動車".to_owned(),
            kind: InstrumentKind::ListedStock,
            currency: Currency::Jpy,
        })
        .unwrap();
    for (kind, amount) in [
        (TransactionKind::Buy, 300000),
        (TransactionKind::Sell, 500000),
    ] {
        db.insert_securities_transaction(&NewSecuritiesTransaction {
            account_id: account.id,
            instrument_id: instrument.id,
            kind,
            trade_date: iso("2025-06-10"),
            contract_date: None,
            quantity: 100,
            price: None,
            gross_amount: FxAmount::new(Currency::Jpy, amount),
            fee: FxAmount::new(Currency::Jpy, 0),
            fx: None,
            withholding_tax: Yen::ZERO,
            memo: None,
        })
        .unwrap();
    }
    db.insert_securities_income(&NewSecuritiesIncome {
        account_id: account.id,
        instrument_id: instrument.id,
        kind: IncomeKind::Dividend,
        paid_on: iso("2025-07-01"),
        gross_amount: FxAmount::new(Currency::Jpy, 10000),
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        fx: None,
        withholding_tax: Yen::ZERO,
        memo: None,
    })
    .unwrap();
    db.upsert_securities_carryover(&CarryoverLoss {
        year: TaxYear::new(2023).unwrap(),
        amount: Yen::new(50000),
    })
    .unwrap();

    let envelope = structured(
        server
            .calc_securities_tax(args::<SecuritiesTaxArgs>(json!({"tax_year": 2025})))
            .await,
    );
    assert_envelope(&envelope);
    assert_eq!(envelope["fiscal_year"], json!(2025));
    assert_eq!(envelope["result"]["listed_gain_after"], json!(150000));
    assert_eq!(envelope["result"]["dividend_income_after"], json!(10000));

    let accounts = db.list_securities_accounts().unwrap();
    let instruments = db.list_securities_instruments().unwrap();
    let transactions = db.list_securities_transactions().unwrap();
    let rsu_vests = db.list_rsu_vests().unwrap();
    let income = db.list_securities_income().unwrap();
    let carryovers = db.list_securities_carryovers().unwrap();
    let expected = calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
        tax_year: TaxYear::new(2025).unwrap(),
        accounts: &accounts,
        instruments: &instruments,
        transactions: &transactions,
        rsu_vests: &rsu_vests,
        income: &income,
        reporting: &[],
        dividend_taxation: &[],
        dividend_method: choai_core::securities::DividendTaxationMethod::Separate,
        carryover_losses: &carryovers,
    })
    .unwrap();
    assert_eq!(envelope["result"], serde_json::to_value(&expected).unwrap());

    let ledger = structured(server.securities_ledger().await);
    assert_eq!(
        ledger["result"]["transactions"].as_array().unwrap().len(),
        2
    );
    assert_eq!(ledger["result"]["income"].as_array().unwrap().len(), 1);
    assert_eq!(ledger["result"]["loss_carryovers"][0]["year"], json!(2023));

    let unsupported = structured_error(
        server
            .calc_securities_tax(args::<SecuritiesTaxArgs>(json!({"tax_year": 2024})))
            .await,
    );
    assert_eq!(unsupported["error"]["code"], json!("validation_error"));
}

#[tokio::test]
async fn preview_and_add_journal_flow() {
    let (db, server) = setup();

    let valid_lines = json!([
        {"side": "debit", "account_code": "5211", "amount": 1000},
        {"side": "credit", "account_code": "1111", "amount": 1000}
    ]);
    let preview = structured(
        server
            .preview_journal(args::<PreviewJournalArgs>(json!({
                "date": "2025-01-10",
                "description": "文房具を購入",
                "counterparty": "文房具店",
                "source": "manual",
                "lines": valid_lines
            })))
            .await,
    );
    assert_envelope(&preview);
    assert_eq!(preview["result"]["valid"], json!(true));
    assert_eq!(preview["result"]["fiscal_year"], json!(2025));
    assert_eq!(
        preview["result"]["content_hash"].as_str().unwrap().len(),
        64
    );
    assert!(
        db.list_journals(TaxYear::new(2025).unwrap())
            .unwrap()
            .is_empty(),
        "preview must not write"
    );

    let invalid = structured(
        server
            .preview_journal(args::<PreviewJournalArgs>(json!({
                "date": "2025-01-10",
                "description": "貸借不一致",
                "source": "manual",
                "lines": [
                    {"side": "debit", "account_code": "5211", "amount": 1000},
                    {"side": "credit", "account_code": "1111", "amount": 500}
                ]
            })))
            .await,
    );
    assert_eq!(invalid["result"]["valid"], json!(false));
    assert!(invalid["result"]["error"].as_str().is_some());
    assert!(
        db.list_journals(TaxYear::new(2025).unwrap())
            .unwrap()
            .is_empty(),
        "invalid preview must not write"
    );

    let added = structured(
        server
            .add_journal(args::<AddJournalArgs>(json!({
                "date": "2025-01-10",
                "description": "文房具を購入",
                "counterparty": "文房具店",
                "lines": valid_lines
            })))
            .await,
    );
    assert_envelope(&added);
    assert_eq!(added["result"]["source"], json!("mcp"));
    assert_eq!(added["fiscal_year"], json!(2025));
    let journals = db.list_journals(TaxYear::new(2025).unwrap()).unwrap();
    assert_eq!(journals.len(), 1);
    assert_eq!(journals[0].source, "mcp");

    let duplicate = structured_error(
        server
            .add_journal(args::<AddJournalArgs>(json!({
                "date": "2025-01-10",
                "description": "文房具を購入",
                "counterparty": "文房具店",
                "lines": valid_lines
            })))
            .await,
    );
    assert_eq!(duplicate["error"]["code"], json!("validation_error"));

    let bad_date = structured_error(
        server
            .add_journal(args::<AddJournalArgs>(json!({
                "date": "2025-13-40",
                "description": "日付不正",
                "lines": valid_lines
            })))
            .await,
    );
    assert_eq!(bad_date["error"]["code"], json!("validation_error"));
}

#[tokio::test]
async fn error_cases_are_tool_errors() {
    let (_db, server) = setup();

    let bad_year = structured_error(
        server
            .trial_balance(args::<FiscalYearArgs>(json!({"fiscal_year": 0})))
            .await,
    );
    assert_eq!(bad_year["error"]["code"], json!("validation_error"));

    let missing_year = structured_error(
        server
            .trial_balance(args::<FiscalYearArgs>(json!({"fiscal_year": 2030})))
            .await,
    );
    assert_eq!(missing_year["error"]["code"], json!("store_error"));

    let bad_limit = structured_error(
        server
            .search_journals(args::<SearchJournalsArgs>(json!({
                "fiscal_year": 2025,
                "limit": 201
            })))
            .await,
    );
    assert_eq!(bad_limit["error"]["code"], json!("validation_error"));

    let unknown_asset = structured_error(
        server
            .depreciation_schedule(args::<DepreciationScheduleArgs>(json!({
                "asset_id": 999,
                "through_year": 2025
            })))
            .await,
    );
    assert_eq!(unknown_asset["error"]["code"], json!("store_error"));

    let unknown_import = structured_error(
        server
            .get_import_source(args::<GetImportSourceArgs>(json!({"id": 999})))
            .await,
    );
    assert_eq!(unknown_import["error"]["code"], json!("not_found"));

    let unknown_account = structured_error(
        server
            .general_ledger(args::<GeneralLedgerArgs>(json!({
                "fiscal_year": 2025,
                "account_code": "9999"
            })))
            .await,
    );
    assert_eq!(unknown_account["error"]["code"], json!("store_error"));
}
