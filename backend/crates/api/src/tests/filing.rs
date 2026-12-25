//! 申告書欄マッピング API の統合テスト。

use choai_core::filing::{FilingMappingInput, map_filing};
use choai_core::securities::{
    AccountKind, CarryoverLoss, DividendTaxationMethod, IncomeKind, InstrumentKind,
    ListedSecuritiesTaxInput, NewSecuritiesAccount, NewSecuritiesIncome, NewSecuritiesInstrument,
    NewSecuritiesTransaction, TransactionKind, calculate_listed_securities_tax,
};
use choai_core::tax::{
    BlueDeduction, IncomeTaxInput, LifeInsurancePaid, MedicalExpenseInput, MedicalMethod,
    calculate_income_tax,
};
use choai_core::{Currency, FxAmount, IsoDate, TaxYear, Yen};
use serde_json::json;

use super::authed;

fn iso(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn income_input(tax_year: i32, salary_revenue: i64) -> IncomeTaxInput {
    IncomeTaxInput {
        tax_year: TaxYear::new(tax_year).unwrap(),
        salary_revenue: Yen::new(salary_revenue),
        income_adjustment_eligible: false,
        business_revenue: Yen::ZERO,
        business_expenses: Yen::ZERO,
        blue_deduction: BlueDeduction::None,
        misc_income: Yen::ZERO,
        social_insurance: Yen::ZERO,
        small_business_mutual_aid: Yen::ZERO,
        life_insurance: LifeInsurancePaid {
            general_new: Yen::ZERO,
            general_old: Yen::ZERO,
            medical_care: Yen::ZERO,
            pension_new: Yen::ZERO,
            pension_old: Yen::ZERO,
        },
        dependent_under_23: false,
        earthquake_insurance: Yen::ZERO,
        old_long_term_insurance: Yen::ZERO,
        medical: MedicalExpenseInput {
            expenses: Yen::ZERO,
            reimbursed: Yen::ZERO,
            self_medication_expenses: Yen::ZERO,
            self_medication_eligible: false,
            method: MedicalMethod::Auto,
        },
        donations: Yen::ZERO,
        other_deductions: Yen::ZERO,
        withholding_tax: Yen::ZERO,
    }
}

fn seed_securities(app: &super::TestApp) {
    let account = app
        .db
        .insert_securities_account(&NewSecuritiesAccount {
            name: "一般口座".to_owned(),
            broker: "SBI".to_owned(),
            kind: AccountKind::General,
        })
        .unwrap();
    let instrument = app
        .db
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
        app.db
            .insert_securities_transaction(&NewSecuritiesTransaction {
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
    app.db
        .insert_securities_income(&NewSecuritiesIncome {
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
    app.db
        .upsert_securities_carryover(&CarryoverLoss {
            year: TaxYear::new(2023).unwrap(),
            amount: Yen::new(50000),
        })
        .unwrap();
}

#[tokio::test]
async fn filing_mapping_without_securities_matches_core() {
    let app = super::setup();
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/filing/mapping",
        Some(json!({
            "income": {"tax_year": 2025, "salary_revenue": 5000000}
        })),
    )
    .await;
    assert_eq!(status, 200, "body: {body}");

    let tax = calculate_income_tax(&income_input(2025, 5000000)).unwrap();
    let expected = map_filing(&FilingMappingInput {
        tax: &tax,
        securities: None,
    })
    .unwrap();
    assert_eq!(body, serde_json::to_value(&expected).unwrap());
    assert!(
        body["fields"]
            .as_array()
            .is_some_and(|fields| !fields.is_empty())
    );
    assert!(
        body["sources"]
            .as_array()
            .is_some_and(|sources| !sources.is_empty())
    );
    let forms: Vec<&str> = body["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|field| field["form"].as_str())
        .collect();
    assert!(
        forms.iter().all(|form| *form == "first"),
        "forms: {forms:?}"
    );
}

#[tokio::test]
async fn filing_mapping_with_securities_matches_core() {
    let app = super::setup();
    seed_securities(&app);

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/filing/mapping",
        Some(json!({
            "income": {"tax_year": 2025, "salary_revenue": 5000000},
            "securities": {"tax_year": 2025}
        })),
    )
    .await;
    assert_eq!(status, 200, "body: {body}");

    let tax = calculate_income_tax(&income_input(2025, 5000000)).unwrap();
    let accounts = app.db.list_securities_accounts().unwrap();
    let instruments = app.db.list_securities_instruments().unwrap();
    let transactions = app.db.list_securities_transactions().unwrap();
    let rsu_vests = app.db.list_rsu_vests().unwrap();
    let income = app.db.list_securities_income().unwrap();
    let carryovers = app.db.list_securities_carryovers().unwrap();
    let securities = calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
        tax_year: TaxYear::new(2025).unwrap(),
        accounts: &accounts,
        instruments: &instruments,
        transactions: &transactions,
        rsu_vests: &rsu_vests,
        income: &income,
        reporting: &[],
        dividend_taxation: &[],
        dividend_method: DividendTaxationMethod::Separate,
        carryover_losses: &carryovers,
    })
    .unwrap();
    let expected = map_filing(&FilingMappingInput {
        tax: &tax,
        securities: Some(&securities),
    })
    .unwrap();
    assert_eq!(body, serde_json::to_value(&expected).unwrap());

    let forms: Vec<&str> = body["fields"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|field| field["form"].as_str())
        .collect();
    assert!(forms.contains(&"third"), "forms: {forms:?}");
    assert!(
        forms.contains(&"listed_loss_supplementary"),
        "forms: {forms:?}"
    );
}

#[tokio::test]
async fn filing_mapping_validation_errors() {
    let app = super::setup();

    // 所得税と証券の年分不一致 → 422。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/filing/mapping",
        Some(json!({
            "income": {"tax_year": 2025, "salary_revenue": 5000000},
            "securities": {"tax_year": 2026}
        })),
    )
    .await;
    assert_eq!(status, 422, "body: {body}");
    assert_eq!(body["error"]["code"], json!("validation_error"));

    // 未対応年分 → 422。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/filing/mapping",
        Some(json!({
            "income": {"tax_year": 2024, "salary_revenue": 5000000}
        })),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    // 年分 0 → 400。
    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/filing/mapping",
        Some(json!({"income": {"tax_year": 0}})),
    )
    .await;
    assert_eq!(status, 400);

    // 未知フィールド → 400。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/filing/mapping",
        Some(json!({
            "income": {"tax_year": 2025, "salary_revenue": 5000000},
            "unknown": true
        })),
    )
    .await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["code"], json!("invalid_request"));
}
