//! 税計算 API の統合テスト。

use choai_core::tax::{
    BlueDeduction, ForeignTaxCarryover, ForeignTaxCreditExtra, ForeignTaxCreditInput,
    GeneralDividendIncome, IncomeTaxInput, LifeInsurancePaid, LocalTaxResidence,
    MedicalExpenseInput, MedicalMethod, SecuritiesTaxSummary, calculate_foreign_tax_credit,
    calculate_income_tax, calculate_income_tax_with_securities,
};
use choai_core::{TaxYear, Yen};
use serde_json::{Value, json};

use super::{authed, call};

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

fn assert_n11(body: &Value) {
    assert!(body["sources"].as_array().is_some_and(|a| !a.is_empty()));
    assert!(
        body["assumptions"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert!(body["disclaimer"].as_str().is_some_and(|s| !s.is_empty()));
}

#[tokio::test]
async fn tax_endpoints_require_auth() {
    let app = super::setup();
    for uri in ["/v1/tax/income", "/v1/tax/foreign-credit"] {
        let (status, _, body) =
            call(&app.app, "POST", uri, None, Some(json!({"tax_year": 2025}))).await;
        assert_eq!(status, 401);
        assert_eq!(body["error"]["code"], json!("unauthorized"));
    }
}

#[tokio::test]
async fn income_without_securities_matches_core() {
    let app = super::setup();
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/income",
        Some(json!({"tax_year": 2025, "salary_revenue": 5_000_000})),
    )
    .await;
    assert_eq!(status, 200);
    let expected = calculate_income_tax(&income_input(2025, 5_000_000)).unwrap();
    assert_eq!(body, serde_json::to_value(&expected).unwrap());
    assert_eq!(body["income"]["salary_income"], json!(3_560_000));
    assert_n11(&body);
}

#[tokio::test]
async fn income_tax_year_2026_uses_reiwa8_rules() {
    let app = super::setup();
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/income",
        Some(json!({"tax_year": 2026, "salary_revenue": 5_000_000})),
    )
    .await;
    assert_eq!(status, 200);
    let expected = calculate_income_tax(&income_input(2026, 5_000_000)).unwrap();
    assert_eq!(body, serde_json::to_value(&expected).unwrap());
    assert_eq!(body["deductions"]["basic"], json!(1_040_000));
    assert_eq!(body["rules_label"], json!("令和8年分"));
}

#[tokio::test]
async fn income_with_securities_matches_core() {
    let app = super::setup();
    let mut input = income_input(2025, 6_000_000);
    input.withholding_tax = Yen::new(200_000);
    let securities = SecuritiesTaxSummary {
        tax_year: TaxYear::new(2025).unwrap(),
        rsu_salary_revenue: Yen::new(1_000_000),
        general_dividends: GeneralDividendIncome {
            domestic_stock: Yen::new(500_000),
            fund_distribution: Yen::new(100_000),
            foreign: Yen::new(50_000),
        },
        separate_listed_gain_before: Yen::new(1_000_000),
        separate_listed_gain_after: Yen::new(1_000_000),
        separate_dividend_before: Yen::new(300_000),
        separate_dividend_after: Yen::new(300_000),
        separate_interest_before: Yen::new(100_000),
        separate_interest_after: Yen::new(100_000),
        reported_withholding_tax: Yen::new(300_000),
        foreign_tax_paid: Yen::new(50_000),
        foreign_source_income: Yen::new(400_000),
    };
    let extra = ForeignTaxCreditExtra {
        rsu_foreign_income: Yen::new(500_000),
        rsu_foreign_tax_paid: Yen::new(80_000),
        local_tax_residence: LocalTaxResidence::DesignatedCity,
    };
    let carryovers = [ForeignTaxCarryover {
        year: TaxYear::new(2024).unwrap(),
        excess: Yen::new(100_000),
        income_margin: Yen::new(20_000),
        prefectural_margin: Yen::new(5_000),
        municipal_margin: Yen::new(5_000),
    }];
    let expected =
        calculate_income_tax_with_securities(&input, &securities, &extra, &carryovers).unwrap();

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/income",
        Some(json!({
            "tax_year": 2025,
            "salary_revenue": 6_000_000,
            "withholding_tax": 200_000,
            "securities": {
                "tax_year": 2025,
                "rsu_salary_revenue": 1_000_000,
                "general_dividends": {"domestic_stock": 500_000, "fund_distribution": 100_000, "foreign": 50_000},
                "separate_listed_gain_before": 1_000_000,
                "separate_listed_gain_after": 1_000_000,
                "separate_dividend_before": 300_000,
                "separate_dividend_after": 300_000,
                "separate_interest_before": 100_000,
                "separate_interest_after": 100_000,
                "reported_withholding_tax": 300_000,
                "foreign_tax_paid": 50_000,
                "foreign_source_income": 400_000
            },
            "foreign_tax_credit": {
                "rsu_foreign_income": 500_000,
                "rsu_foreign_tax_paid": 80_000,
                "local_tax_residence": "designated_city"
            },
            "foreign_tax_carryovers": [
                {"year": 2024, "excess": 100_000, "income_margin": 20_000, "prefectural_margin": 5_000, "municipal_margin": 5_000}
            ]
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body, serde_json::to_value(&expected).unwrap());
    assert!(
        body["foreign_tax_credit"]["income_tax_credit"]
            .as_i64()
            .unwrap()
            > 0
    );
    assert!(body["dividend_credit"].as_i64().unwrap() > 0);
    assert!(body["separate_taxable_base"].as_i64().unwrap() > 0);
    assert!(
        body["foreign_tax_credit"]["carryover_used"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert_n11(&body);
    assert_n11(&body["foreign_tax_credit"]);
}

#[tokio::test]
async fn income_request_errors_are_400() {
    let app = super::setup();
    for body in [
        json!({"tax_year": 0}),
        json!({"tax_year": "2025"}),
        json!({"tax_year": 2025, "unknown_field": 1}),
        json!({"tax_year": 2025, "blue_deduction": "bogus"}),
        json!({
            "tax_year": 2025,
            "securities": {"tax_year": 2025},
            "foreign_tax_carryovers": [
                {"year": 0, "excess": 1, "income_margin": 0, "prefectural_margin": 0, "municipal_margin": 0}
            ]
        }),
    ] {
        let (status, _, _) = authed(&app.app, "POST", "/v1/tax/income", Some(body)).await;
        assert_eq!(status, 400);
    }
}

#[tokio::test]
async fn income_domain_errors_are_422() {
    let app = super::setup();

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/income",
        Some(json!({"tax_year": 2025, "salary_revenue": -1})),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("負の値")
    );

    for body in [
        json!({"tax_year": 2024, "salary_revenue": 1_000_000}),
        json!({"tax_year": 2030}),
        json!({"tax_year": 2025, "securities": {"tax_year": 2024}}),
        json!({"tax_year": 2025, "foreign_tax_credit": {}}),
        json!({
            "tax_year": 2025,
            "foreign_tax_carryovers": [
                {"year": 2024, "excess": 1, "income_margin": 0, "prefectural_margin": 0, "municipal_margin": 0}
            ]
        }),
    ] {
        let (status, _, body) = authed(&app.app, "POST", "/v1/tax/income", Some(body)).await;
        assert_eq!(status, 422);
        assert_eq!(body["error"]["code"], json!("validation_error"));
    }
}

#[tokio::test]
async fn foreign_credit_matches_core() {
    let app = super::setup();
    let carryovers = [ForeignTaxCarryover {
        year: TaxYear::new(2024).unwrap(),
        excess: Yen::new(50_000),
        income_margin: Yen::new(10_000),
        prefectural_margin: Yen::new(3_000),
        municipal_margin: Yen::new(3_000),
    }];
    let input = ForeignTaxCreditInput {
        tax_year: TaxYear::new(2025).unwrap(),
        income_tax_before_credit: Yen::new(500_000),
        reconstruction_tax_before_credit: Yen::new(10_500),
        total_income_amount: Yen::new(6_000_000),
        foreign_income: Yen::new(1_000_000),
        foreign_tax_paid: Yen::new(200_000),
        local_tax_residence: LocalTaxResidence::DesignatedCity,
        carryovers: &carryovers,
    };
    let expected = calculate_foreign_tax_credit(&input).unwrap();

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({
            "tax_year": 2025,
            "income_tax_before_credit": 500_000,
            "reconstruction_tax_before_credit": 10_500,
            "total_income_amount": 6_000_000,
            "foreign_income": 1_000_000,
            "foreign_tax_paid": 200_000,
            "local_tax_residence": "designated_city",
            "carryovers": [
                {"year": 2024, "excess": 50_000, "income_margin": 10_000, "prefectural_margin": 3_000, "municipal_margin": 3_000}
            ]
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(body, serde_json::to_value(&expected).unwrap());
    assert!(body["income_tax_credit"].as_i64().unwrap() > 0);
    assert!(
        body["carryover_used"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert_n11(&body);
}

#[tokio::test]
async fn foreign_credit_validation_errors() {
    let app = super::setup();

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({"tax_year": 2025, "foreign_tax_paid": -1})),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({
            "tax_year": 2025,
            "carryovers": [
                {"year": 2020, "excess": 1, "income_margin": 0, "prefectural_margin": 0, "municipal_margin": 0}
            ]
        })),
    )
    .await;
    assert_eq!(status, 422);

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({
            "tax_year": 2025,
            "carryovers": [
                {"year": 2024, "excess": 1, "income_margin": 0, "prefectural_margin": 0, "municipal_margin": 0},
                {"year": 2024, "excess": 2, "income_margin": 0, "prefectural_margin": 0, "municipal_margin": 0}
            ]
        })),
    )
    .await;
    assert_eq!(status, 422);

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({
            "tax_year": 2025,
            "carryovers": [
                {"year": 2024, "excess": 0, "income_margin": 0, "prefectural_margin": 0, "municipal_margin": 0}
            ]
        })),
    )
    .await;
    assert_eq!(status, 422);

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({"tax_year": 2024})),
    )
    .await;
    assert_eq!(status, 422);

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({"tax_year": 2025, "unknown_field": 1})),
    )
    .await;
    assert_eq!(status, 400);

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/foreign-credit",
        Some(json!({"tax_year": 2025, "local_tax_residence": "bogus"})),
    )
    .await;
    assert_eq!(status, 400);
}
