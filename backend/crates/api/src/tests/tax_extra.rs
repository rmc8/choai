//! 消費税・住民税・ふるさと納税 API の統合テスト。

use axum::http::StatusCode;
use serde_json::json;

use super::{authed, call};

#[tokio::test]
async fn tax_extra_endpoints_require_auth() {
    let app = super::setup();
    for uri in [
        "/v1/tax/consumption",
        "/v1/tax/resident",
        "/v1/tax/furusato-limit",
        "/v1/tax/housing-loan-credit",
    ] {
        let (status, _, payload) = call(&app.app, "POST", uri, None, Some(json!({}))).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(payload["error"]["code"], "unauthorized");
    }
}

#[tokio::test]
async fn consumption_tax_endpoint_and_errors() {
    let app = super::setup();

    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/tax/consumption",
        Some(json!({
            "tax_year": 2025,
            "method": "two_wari_special",
            "standard_sales_tax_included": 5_500_000
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(payload["standard_taxable_base"], 5_000_000);
    assert_eq!(payload["output_national_tax"], 390_000);
    assert_eq!(payload["input_credit_national_tax"], 312_000);
    assert_eq!(payload["national_tax_due"], 78_000);
    assert_eq!(payload["local_tax_due"], 22_000);
    assert_eq!(payload["total_filing_tax"], 100_000);

    // 未対応年分 → 422
    let (status, _, err) = authed(
        &app.app,
        "POST",
        "/v1/tax/consumption",
        Some(json!({
            "tax_year": 2024,
            "method": "standard"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"]["code"], "validation_error");

    // tax_year 範囲外 → 400
    let (status, _, err) = authed(
        &app.app,
        "POST",
        "/v1/tax/consumption",
        Some(json!({
            "tax_year": 0,
            "method": "standard"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(err["error"]["code"], "invalid_request");
}

#[tokio::test]
async fn resident_tax_and_furusato_limit_endpoints() {
    let app = super::setup();
    let body = json!({
        "tax_year": 2025,
        "total_income": 4_000_000,
        "deductions_excluding_basic": 600_000,
        "human_deduction_diff": 50_000,
        "income_tax_marginal_rate_percent": 10,
        "furusato_donation": 50_000
    });

    let (status, _, res) = authed(&app.app, "POST", "/v1/tax/resident", Some(body.clone())).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["basic_deduction"], 430_000);
    assert_eq!(res["taxable_income"], 2_970_000);
    assert_eq!(res["income_levy_before_furusato"], 294_500);
    assert_eq!(res["per_capita_tax"], 4_000);
    assert_eq!(res["forest_environment_tax"], 1_000);
    assert_eq!(res["furusato"]["donation"], 50_000);

    let (status, _, limit) = authed(&app.app, "POST", "/v1/tax/furusato-limit", Some(body)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(limit["income_levy_before_furusato"], 294_500);
    assert_eq!(limit["resident_special_credit_limit"], 58_900);
    assert!(limit["estimated_limit"].as_i64().unwrap() > 70_000);

    // 負の入力 → 422
    let (status, _, err) = authed(
        &app.app,
        "POST",
        "/v1/tax/resident",
        Some(json!({
            "tax_year": 2025,
            "total_income": -1
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"]["code"], "validation_error");
}

#[tokio::test]
async fn housing_loan_credit_endpoint() {
    let app = super::setup();
    let (status, _, res) = authed(
        &app.app,
        "POST",
        "/v1/tax/housing-loan-credit",
        Some(json!({
            "residence_year": 2025,
            "total_income": 6_000_000,
            "year_end_loan_balance": 40_000_000,
            "category": "zeh_level",
            "child_rearing_or_young_couple": false,
            "income_tax_before_credit": 180_000,
            "resident_taxable_income": 4_000_000
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(res["eligible"], true);
    assert_eq!(res["loan_limit"], 35_000_000);
    assert_eq!(res["credit_before_tax_cap"], 245_000);
    assert_eq!(res["income_tax_credit"], 180_000);
    assert_eq!(res["unused_credit"], 65_000);
    assert_eq!(res["estimated_resident_tax_credit"], 65_000);

    let (status, _, err) = authed(
        &app.app,
        "POST",
        "/v1/tax/housing-loan-credit",
        Some(json!({
            "residence_year": 2024,
            "category": "zeh_level"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(err["error"]["code"], "validation_error");
}
