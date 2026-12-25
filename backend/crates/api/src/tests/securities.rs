//! 証券 API・証券税計算 API・検証 API の統合テスト。

use choai_core::securities::{
    CarryoverLoss, DividendTaxationEntry, DividendTaxationMethod, ListedSecuritiesTaxInput,
    calculate_listed_securities_tax,
};
use choai_core::{TaxYear, Yen};
use choai_store::StoreError;
use serde_json::{Value, json};

use super::{authed, call};

fn usd_fx(kind: &str, numerator: i64) -> Value {
    json!({
        "rate_date": "2025-06-02",
        "kind": kind,
        "source": "manual",
        "numerator": numerator,
        "denominator": 1,
        "rounding": "floor"
    })
}

async fn create_account(app: &super::TestApp, name: &str, kind: &str) -> i64 {
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/accounts",
        Some(json!({"name": name, "broker": "SBI", "kind": kind})),
    )
    .await;
    assert_eq!(status, 201);
    body["id"].as_i64().unwrap()
}

async fn create_instrument(app: &super::TestApp, symbol: &str, kind: &str, currency: &str) -> i64 {
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/instruments",
        Some(json!({
            "symbol": symbol,
            "name": symbol,
            "kind": kind,
            "currency": currency
        })),
    )
    .await;
    assert_eq!(status, 201);
    body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn securities_and_verify_endpoints_require_auth() {
    let app = super::setup();
    for (method, uri) in [
        ("GET", "/v1/securities/accounts"),
        ("POST", "/v1/securities/accounts"),
        ("GET", "/v1/securities/transactions"),
        ("POST", "/v1/tax/securities"),
        ("GET", "/v1/verify"),
    ] {
        let (status, _, body) =
            call(&app.app, method, uri, None, Some(json!({"tax_year": 2025}))).await;
        assert_eq!(status, 401, "{method} {uri}");
        assert_eq!(body["error"]["code"], json!("unauthorized"));
    }
}

#[tokio::test]
async fn accounts_and_instruments_crud() {
    let app = super::setup();

    let (status, _, account) = authed(
        &app.app,
        "POST",
        "/v1/securities/accounts",
        Some(json!({"name": "一般口座", "broker": "SBI", "kind": "general"})),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(account["name"], json!("一般口座"));
    assert_eq!(account["kind"], json!("general"));
    let account_id = account["id"].as_i64().unwrap();

    // 重複は 409。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/accounts",
        Some(json!({"name": "一般口座", "broker": "SBI", "kind": "general"})),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["code"], json!("conflict"));

    let (status, _, list) = authed(&app.app, "GET", "/v1/securities/accounts", None).await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);

    let (status, _, got) = authed(
        &app.app,
        "GET",
        &format!("/v1/securities/accounts/{account_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(got, account);

    let (status, _, body) = authed(&app.app, "GET", "/v1/securities/accounts/999", None).await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));

    let (status, _, _) = authed(&app.app, "GET", "/v1/securities/accounts/0", None).await;
    assert_eq!(status, 400);

    let instrument_id = create_instrument(&app, "7203", "listed_stock", "JPY").await;
    let (status, _, body) = authed(&app.app, "GET", "/v1/securities/instruments", None).await;
    assert_eq!(status, 200);
    assert_eq!(body[0]["symbol"], json!("7203"));
    assert_eq!(body[0]["currency"], json!("JPY"));
    let (status, _, got) = authed(
        &app.app,
        "GET",
        &format!("/v1/securities/instruments/{instrument_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(got["id"], json!(instrument_id));

    // 未対応通貨の組合せは 422。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/instruments",
        Some(json!({
            "symbol": "BAD",
            "name": "Bad",
            "kind": "listed_stock",
            "currency": "USD"
        })),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    // 未使用の口座・銘柄は削除できる。
    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/securities/instruments/{instrument_id}"),
        None,
    )
    .await;
    assert_eq!(status, 204);
    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/securities/accounts/{account_id}"),
        None,
    )
    .await;
    assert_eq!(status, 204);
    let (status, _, body) = authed(
        &app.app,
        "GET",
        &format!("/v1/securities/instruments/{instrument_id}"),
        None,
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));
}

#[tokio::test]
async fn transactions_income_rsu_crud_and_validation() {
    let app = super::setup();
    let account_id = create_account(&app, "特定口座", "specified_withholding").await;
    let jpy_id = create_instrument(&app, "7203", "listed_stock", "JPY").await;
    let usd_id = create_instrument(&app, "VT", "foreign_listed_stock", "USD").await;

    // JPY の売買。
    let (status, _, created) = authed(
        &app.app,
        "POST",
        "/v1/securities/transactions",
        Some(json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 100,
            "price": 3000,
            "gross_amount": 300000
        })),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(created["yen_gross_amount"], json!(300000));
    assert_eq!(created["fx"], Value::Null);
    let tx_id = created["id"].as_i64().unwrap();

    let (status, _, got) = authed(
        &app.app,
        "GET",
        &format!("/v1/securities/transactions/{tx_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(got, created);

    // USD の取引は fx と約定日が必須、円換算額が固定される。
    let (status, _, usd_tx) = authed(
        &app.app,
        "POST",
        "/v1/securities/transactions",
        Some(json!({
            "account_id": account_id,
            "instrument_id": usd_id,
            "kind": "buy",
            "trade_date": "2025-06-10",
            "contract_date": "2025-06-05",
            "quantity": 100,
            "price": 1000,
            "gross_amount": 100000,
            "fee": 500,
            "fx": usd_fx("tts", 150)
        })),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(usd_tx["yen_gross_amount"], json!(150000));
    assert_eq!(usd_tx["yen_fee"], json!(750));
    assert_eq!(usd_tx["currency"].is_null(), json!(true));

    // 検証エラーは 422。
    for bad in [
        json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 0,
            "gross_amount": 300000
        }),
        json!({
            "account_id": account_id,
            "instrument_id": usd_id,
            "kind": "buy",
            "trade_date": "2025-06-10",
            "contract_date": "2025-06-05",
            "quantity": 1,
            "gross_amount": 1000
        }),
        json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 1,
            "gross_amount": -1
        }),
    ] {
        let (status, _, body) =
            authed(&app.app, "POST", "/v1/securities/transactions", Some(bad)).await;
        assert_eq!(status, 422, "body: {body}");
        assert_eq!(body["error"]["code"], json!("validation_error"));
    }

    // 未知の口座・銘柄は 404。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/transactions",
        Some(json!({
            "account_id": 999,
            "instrument_id": jpy_id,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 1,
            "gross_amount": 1000
        })),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/transactions",
        Some(json!({
            "account_id": account_id,
            "instrument_id": 999,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 1,
            "gross_amount": 1000
        })),
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));

    // 使用中の口座・銘柄は削除できない（409）。
    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/securities/accounts/{account_id}"),
        None,
    )
    .await;
    assert_eq!(status, 409);
    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/securities/instruments/{jpy_id}"),
        None,
    )
    .await;
    assert_eq!(status, 409);

    // 収益（USD 配当）。
    let (status, _, income) = authed(
        &app.app,
        "POST",
        "/v1/securities/income",
        Some(json!({
            "account_id": account_id,
            "instrument_id": usd_id,
            "kind": "dividend",
            "paid_on": "2025-07-01",
            "gross_amount": 2500,
            "foreign_tax": 250,
            "fx": usd_fx("ttm", 150)
        })),
    )
    .await;
    assert_eq!(status, 201);
    assert_eq!(income["yen_gross_amount"], json!(3750));
    assert_eq!(income["yen_foreign_tax"], json!(375));
    let income_id = income["id"].as_i64().unwrap();
    let (status, _, list) = authed(&app.app, "GET", "/v1/securities/income", None).await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);
    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/securities/income/{income_id}"),
        None,
    )
    .await;
    assert_eq!(status, 204);

    // RSU 受給（USD、給与は TTM・取得費は TTS）。
    let (status, _, rsu) = authed(
        &app.app,
        "POST",
        "/v1/securities/rsu-vests",
        Some(json!({
            "account_id": account_id,
            "instrument_id": usd_id,
            "vested_on": "2025-03-01",
            "shares": 10,
            "fair_value": 10000,
            "gross_amount": 100000,
            "fx": usd_fx("ttm", 150),
            "cost_fx": usd_fx("tts", 151),
            "foreign_tax": 1000
        })),
    )
    .await;
    assert_eq!(status, 201, "body: {rsu}");
    assert_eq!(rsu["yen_amount"], json!(150000));
    assert_eq!(rsu["yen_cost_amount"], json!(151000));
    assert_eq!(rsu["yen_foreign_tax"], json!(1500));
    let rsu_id = rsu["id"].as_i64().unwrap();
    let (status, _, got) = authed(
        &app.app,
        "GET",
        &format!("/v1/securities/rsu-vests/{rsu_id}"),
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(got, rsu);
    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/securities/rsu-vests/{rsu_id}"),
        None,
    )
    .await;
    assert_eq!(status, 204);

    // 削除済みは 404。
    let (status, _, body) = authed(
        &app.app,
        "GET",
        &format!("/v1/securities/rsu-vests/{rsu_id}"),
        None,
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));
}

#[tokio::test]
async fn carryovers_put_list_delete() {
    let app = super::setup();

    let (status, _, saved) = authed(
        &app.app,
        "PUT",
        "/v1/securities/loss-carryovers/2023",
        Some(json!({"amount": 100000})),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(saved, json!({"year": 2023, "amount": 100000}));

    let (status, _, list) = authed(&app.app, "GET", "/v1/securities/loss-carryovers", None).await;
    assert_eq!(status, 200);
    assert_eq!(list, json!([{"year": 2023, "amount": 100000}]));

    let (status, _, body) = authed(
        &app.app,
        "PUT",
        "/v1/securities/loss-carryovers/2024",
        Some(json!({"amount": 0})),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        "/v1/securities/loss-carryovers/2023",
        None,
    )
    .await;
    assert_eq!(status, 204);
    let (status, _, body) = authed(
        &app.app,
        "DELETE",
        "/v1/securities/loss-carryovers/2023",
        None,
    )
    .await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));

    // 年分 0 は 400。
    let (status, _, _) = authed(
        &app.app,
        "PUT",
        "/v1/securities/loss-carryovers/0",
        Some(json!({"amount": 1000})),
    )
    .await;
    assert_eq!(status, 400);

    let (status, _, saved) = authed(
        &app.app,
        "PUT",
        "/v1/securities/foreign-tax-carryovers/2024",
        Some(json!({
            "excess": 1000,
            "income_margin": 200,
            "prefectural_margin": 50,
            "municipal_margin": 50
        })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        saved,
        json!({
            "year": 2024,
            "excess": 1000,
            "income_margin": 200,
            "prefectural_margin": 50,
            "municipal_margin": 50
        })
    );
    let (status, _, list) = authed(
        &app.app,
        "GET",
        "/v1/securities/foreign-tax-carryovers",
        None,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(list.as_array().unwrap().len(), 1);

    // 全項目 0 は 422。
    let (status, _, body) = authed(
        &app.app,
        "PUT",
        "/v1/securities/foreign-tax-carryovers/2024",
        Some(json!({
            "excess": 0,
            "income_margin": 0,
            "prefectural_margin": 0,
            "municipal_margin": 0
        })),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        "/v1/securities/foreign-tax-carryovers/2024",
        None,
    )
    .await;
    assert_eq!(status, 204);
}

#[tokio::test]
async fn tax_securities_matches_core_and_feeds_income() {
    let app = super::setup();
    let account_id = create_account(&app, "一般口座", "general").await;
    let jpy_id = create_instrument(&app, "7203", "listed_stock", "JPY").await;

    for body in [
        json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 100,
            "gross_amount": 300000
        }),
        json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "sell",
            "trade_date": "2025-06-10",
            "quantity": 100,
            "gross_amount": 500000
        }),
    ] {
        let (status, _, body) =
            authed(&app.app, "POST", "/v1/securities/transactions", Some(body)).await;
        assert_eq!(status, 201, "body: {body}");
    }
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/income",
        Some(json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "dividend",
            "paid_on": "2025-07-01",
            "gross_amount": 10000
        })),
    )
    .await;
    assert_eq!(status, 201, "body: {body}");
    let (status, _, body) = authed(
        &app.app,
        "PUT",
        "/v1/securities/loss-carryovers/2023",
        Some(json!({"amount": 50000})),
    )
    .await;
    assert_eq!(status, 200, "body: {body}");

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/securities",
        Some(json!({"tax_year": 2025})),
    )
    .await;
    assert_eq!(status, 200, "body: {body}");

    // 保存済みレコードからコアを直接呼んだ結果と一致する。
    let accounts = app.db.list_securities_accounts().unwrap();
    let instruments = app.db.list_securities_instruments().unwrap();
    let transactions = app.db.list_securities_transactions().unwrap();
    let rsu_vests = app.db.list_rsu_vests().unwrap();
    let income = app.db.list_securities_income().unwrap();
    let carryovers = app.db.list_securities_carryovers().unwrap();
    let reporting: Vec<(i64, _)> = Vec::new();
    let dividend_taxation: Vec<DividendTaxationEntry> = Vec::new();
    let expected = calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
        tax_year: TaxYear::new(2025).unwrap(),
        accounts: &accounts,
        instruments: &instruments,
        transactions: &transactions,
        rsu_vests: &rsu_vests,
        income: &income,
        reporting: &reporting,
        dividend_taxation: &dividend_taxation,
        dividend_method: DividendTaxationMethod::Separate,
        carryover_losses: &carryovers,
    })
    .unwrap();
    let mut expected_value = serde_json::to_value(&expected).unwrap();
    expected_value["securities_summary"] = serde_json::to_value(
        crate::tax_dto::SecuritiesTaxSummaryDto::from(expected.to_tax_summary()),
    )
    .unwrap();
    assert_eq!(body, expected_value);

    // 検算しやすい値を確認する。
    assert_eq!(body["listed_gain_after_offset"], json!(200000));
    assert_eq!(body["listed_gain_after"], json!(150000));
    assert_eq!(body["dividend_income_after"], json!(10000));

    // サマリーをそのまま /v1/tax/income へ渡せる。
    let summary = body["securities_summary"].clone();
    let (status, _, income_body) = authed(
        &app.app,
        "POST",
        "/v1/tax/income",
        Some(json!({
            "tax_year": 2025,
            "salary_revenue": 5_000_000,
            "securities": summary
        })),
    )
    .await;
    assert_eq!(status, 200, "body: {income_body}");

    // 口座ごとの選択を受け付ける（特定口座で申告不要、記録なし）。
    let specified_id = create_account(&app, "特定口座", "specified_withholding").await;
    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/securities",
        Some(json!({
            "tax_year": 2025,
            "reporting": [{"account_id": specified_id, "reporting": "omit"}],
            "dividend_taxation": [{"account_id": specified_id, "taxation": "omit"}]
        })),
    )
    .await;
    assert_eq!(status, 200);
    // 一般口座で申告不要は 422（core の検証）。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/securities",
        Some(json!({
            "tax_year": 2025,
            "reporting": [{"account_id": account_id, "reporting": "omit"}]
        })),
    )
    .await;
    assert_eq!(status, 422, "body: {body}");
    assert_eq!(body["error"]["code"], json!("validation_error"));

    // 未対応年分は 422、年分 0 は 400。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/securities",
        Some(json!({"tax_year": 2024})),
    )
    .await;
    assert_eq!(status, 422);
    assert_eq!(body["error"]["code"], json!("validation_error"));
    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/tax/securities",
        Some(json!({"tax_year": 0})),
    )
    .await;
    assert_eq!(status, 400);
}

#[tokio::test]
async fn verify_reports_empty_and_detects_corruption() {
    let app = super::setup();
    let (status, _, body) = authed(&app.app, "GET", "/v1/verify", None).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!({"issues": []}));

    let account_id = create_account(&app, "一般口座", "general").await;
    let jpy_id = create_instrument(&app, "7203", "listed_stock", "JPY").await;
    let (status, _, tx) = authed(
        &app.app,
        "POST",
        "/v1/securities/transactions",
        Some(json!({
            "account_id": account_id,
            "instrument_id": jpy_id,
            "kind": "buy",
            "trade_date": "2025-01-10",
            "quantity": 100,
            "gross_amount": 300000
        })),
    )
    .await;
    assert_eq!(status, 201, "body: {tx}");

    // 正常なら問題なし。
    let (status, _, body) = authed(&app.app, "GET", "/v1/verify", None).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!({"issues": []}));

    // 円換算額を改ざんすると検証で検出される。
    let tx_id = tx["id"].as_i64().unwrap();
    app.db
        .with_conn(|conn| -> Result<(), StoreError> {
            conn.execute(
                "UPDATE securities_transactions SET yen_gross_amount = yen_gross_amount + 1 WHERE id = ?1",
                [tx_id],
            )?;
            Ok(())
        })
        .unwrap();
    let (status, _, body) = authed(&app.app, "GET", "/v1/verify", None).await;
    assert_eq!(status, 200);
    let issues = body["issues"].as_array().unwrap();
    assert!(
        issues
            .iter()
            .any(|issue| issue["code"] == json!("securities_yen_mismatch")),
        "issues: {body}"
    );
}

#[tokio::test]
async fn tax_securities_with_rsu_and_usd_reports_consistently() {
    let app = super::setup();
    let account_id = create_account(&app, "一般口座", "general").await;
    let usd_id = create_instrument(&app, "VT", "foreign_listed_stock", "USD").await;
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/securities/rsu-vests",
        Some(json!({
            "account_id": account_id,
            "instrument_id": usd_id,
            "vested_on": "2025-03-01",
            "shares": 10,
            "gross_amount": 100000,
            "fx": usd_fx("ttm", 150),
            "cost_fx": usd_fx("tts", 151),
            "foreign_tax": 1000
        })),
    )
    .await;
    assert_eq!(status, 201, "body: {body}");

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/tax/securities",
        Some(json!({"tax_year": 2025})),
    )
    .await;
    assert_eq!(status, 200, "body: {body}");
    assert_eq!(body["disposal"]["rsu_salary_revenue"], json!(150000));
    assert_eq!(
        body["securities_summary"]["rsu_salary_revenue"],
        json!(150000)
    );
    assert_eq!(body["securities_summary"]["tax_year"], json!(2025));

    // 保存済みの円換算額とコアの計算結果が変わらないこと（繰越なし）。
    let accounts = app.db.list_securities_accounts().unwrap();
    let instruments = app.db.list_securities_instruments().unwrap();
    let transactions = app.db.list_securities_transactions().unwrap();
    let rsu_vests = app.db.list_rsu_vests().unwrap();
    let income = app.db.list_securities_income().unwrap();
    let carryovers: Vec<CarryoverLoss> = app.db.list_securities_carryovers().unwrap();
    let expected = calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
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
    assert_eq!(
        expected.disposal.rsu_salary_revenue,
        Yen::new(150000),
        "rsu salary revenue"
    );
}
