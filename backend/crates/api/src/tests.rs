//! API の統合テスト（`tower::ServiceExt::oneshot` と `serve` スモーク）。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]
#![allow(
    clippy::unreadable_literal,
    reason = "金額・数量のテスト値は桁区切りより桁数の把握を優先する"
)]
#![allow(
    clippy::too_many_lines,
    reason = "統合テストは 1 シナリオを 1 関数で通して、準備と検証を同じ場所に置く"
)]

mod api_keys;
mod assets;
mod backup;
mod embedded;
mod filing;
mod fx;
mod imports;
mod securities;
mod static_site;
mod tax;
mod tax_extra;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use choai_core::{Account, AccountCategory, OpeningBalance, Side, TaxYear, Yen};
use choai_store::Db;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{ApiConfig, ApiConfigError, ApiState, router, serve};

const TOKEN: &str = "choai-test-token-0123456789abcdef";

struct TestApp {
    app: Router,
    db: Arc<Db>,
}

fn setup() -> TestApp {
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
    let config = ApiConfig::new(TOKEN).unwrap();
    let state = ApiState::new(Arc::clone(&db), config);
    TestApp {
        app: router(state),
        db,
    }
}

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    let mut builder = Request::builder()
        .method(Method::from_bytes(method.as_bytes()).unwrap())
        .uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(value) => {
            builder = builder.header(header::CONTENT_TYPE, "application/json");
            Body::from(serde_json::to_vec(&value).unwrap())
        }
        None => Body::empty(),
    };
    let request = builder.body(body).unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)
            .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()))
    };
    (status, headers, value)
}

async fn authed(
    app: &Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, HeaderMap, Value) {
    call(app, method, uri, Some(TOKEN), body).await
}

fn journal_body(date: &str, description: &str, debit: &str, credit: &str, amount: i64) -> Value {
    json!({
        "date": date,
        "description": description,
        "counterparty": null,
        "source": "api-test",
        "lines": [
            {"side": "debit", "account_code": debit, "amount": amount, "tax_category": "out_of_scope"},
            {"side": "credit", "account_code": credit, "amount": amount, "tax_category": "out_of_scope"}
        ]
    })
}

#[tokio::test]
async fn healthz_and_auth() {
    let app = setup();
    let (status, _, body) = call(&app.app, "GET", "/healthz", None, None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"status": "ok"}));

    let (status, headers, body) = call(&app.app, "GET", "/v1/fiscal-years", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], json!("unauthorized"));
    assert!(headers.get(header::WWW_AUTHENTICATE).is_some());

    let (status, _, body) = call(
        &app.app,
        "GET",
        "/v1/fiscal-years",
        Some("wrong-token-0123456789abcdefghijklmnop"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], json!("unauthorized"));

    let (status, _, body) = call(&app.app, "GET", "/v1/fiscal-years", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([{"year": 2025, "status": "open"}]));

    let config = ApiConfig::new("short").unwrap_err();
    assert!(matches!(config, ApiConfigError::InvalidTokenLength(5)));
    let config = ApiConfig::new("x".repeat(257)).unwrap_err();
    assert!(matches!(config, ApiConfigError::InvalidTokenLength(257)));
    let config = ApiConfig::new(format!("{} y", "x".repeat(40))).unwrap_err();
    assert_eq!(config, ApiConfigError::InvalidTokenChar);
    let config = ApiConfig::new(TOKEN).unwrap();
    assert!(!format!("{config:?}").contains(TOKEN));
}

#[tokio::test]
async fn fiscal_year_lifecycle() {
    let app = setup();
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/fiscal-years",
        Some(json!({"year": 2024})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body, json!({"year": 2024, "status": "open"}));

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/fiscal-years",
        Some(json!({"year": 2024})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], json!("conflict"));

    let (status, _, body) = authed(&app.app, "GET", "/v1/fiscal-years/2024", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["year"], json!(2024));

    let (status, _, body) = authed(
        &app.app,
        "PATCH",
        "/v1/fiscal-years/2024",
        Some(json!({"status": "closed"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"year": 2024, "status": "closed"}));

    let (status, _, body) = authed(&app.app, "GET", "/v1/fiscal-years/2099", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/fiscal-years",
        Some(json!({"year": 0})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/fiscal-years",
        Some(json!({"year": 2026, "extra": true})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let (status, _, body) = authed(
        &app.app,
        "PATCH",
        "/v1/fiscal-years/2099",
        Some(json!({"status": "closed"})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));
}

#[tokio::test]
async fn account_crud_and_conflicts() {
    let app = setup();
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/accounts",
        Some(json!({"code": "1120", "name": "当座預金", "category": "asset"})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(
        body,
        json!({"code": "1120", "name": "当座預金", "category": "asset"})
    );

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/accounts",
        Some(json!({"code": "1120", "name": "重複", "category": "asset"})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], json!("conflict"));

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/accounts",
        Some(json!({"code": "9111", "name": "不正", "category": "asset"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    let (status, _, body) = authed(&app.app, "GET", "/v1/accounts/1120", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], json!("当座預金"));

    let (status, _, body) = authed(
        &app.app,
        "PATCH",
        "/v1/accounts/1120",
        Some(json!({"name": "当座預金（本店）"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["name"], json!("当座預金（本店）"));

    let (status, _, body) = authed(&app.app, "DELETE", "/v1/accounts/1120", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(body, Value::Null);

    let (status, _, body) = authed(&app.app, "GET", "/v1/accounts/1120", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));

    // 使用中の科目（仕訳あり）は削除できない。
    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/journals",
        Some(journal_body("2025-08-01", "仕入", "5211", "1111", 1000)),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _, body) = authed(&app.app, "DELETE", "/v1/accounts/1111", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], json!("conflict"));

    let (status, _, body) = authed(&app.app, "POST", "/v1/accounts", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "仕訳のライフサイクルを 1 テストで通す"
)]
async fn journal_lifecycle_and_audit() {
    let app = setup();
    let body = journal_body("2025-08-01", "文房具", "5211", "1111", 1200);
    let (status, _, created) = authed(&app.app, "POST", "/v1/journals", Some(body.clone())).await;
    assert_eq!(status, StatusCode::CREATED);
    let id = created["id"].as_i64().unwrap();
    assert_eq!(created["fiscal_year"], json!(2025));
    assert_eq!(created["date"], json!("2025-08-01"));
    assert_eq!(created["description"], json!("文房具"));
    assert_eq!(created["source"], json!("api-test"));
    assert_eq!(created["content_hash"].as_str().unwrap().len(), 64);
    assert_eq!(
        created["lines"],
        json!([
            {"side": "debit", "account_code": "5211", "amount": 1200, "tax_category": "out_of_scope"},
            {"side": "credit", "account_code": "1111", "amount": 1200, "tax_category": "out_of_scope"}
        ])
    );

    let (status, _, body) = authed(&app.app, "POST", "/v1/journals", Some(body)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], json!("conflict"));

    let mut unbalanced = journal_body("2025-08-02", "不均衡", "5211", "1111", 1000);
    unbalanced["lines"][1]["amount"] = json!(900);
    let (status, _, body) = authed(&app.app, "POST", "/v1/journals", Some(unbalanced)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    let mut one_line = journal_body("2025-08-02", "1行", "5211", "1111", 1000);
    one_line["lines"] = json!([{"side": "debit", "account_code": "5211", "amount": 1000, "tax_category": "out_of_scope"}]);
    let (status, _, body) = authed(&app.app, "POST", "/v1/journals", Some(one_line)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], json!("validation_error"));

    let bad_date = journal_body("2025/08/01", "不正日付", "5211", "1111", 1000);
    let (status, _, body) = authed(&app.app, "POST", "/v1/journals", Some(bad_date)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let (status, _, list) = authed(&app.app, "GET", "/v1/journals?fiscal_year=2025", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 1);

    let (status, _, body) = authed(&app.app, "GET", "/v1/journals", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let (status, _, body) = authed(&app.app, "GET", "/v1/journals?fiscal_year=2024", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));

    let (status, _, body) = authed(&app.app, "GET", "/v1/journals/99999", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));

    let (status, _, body) = authed(&app.app, "GET", "/v1/journals/abc", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let (status, _, body) = authed(&app.app, "GET", "/v1/journals/0", None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let mut updated = journal_body("2025-08-01", "文房具（訂正）", "5211", "1111", 1300);
    updated["reason"] = json!("金額訂正");
    let (status, _, body) = authed(
        &app.app,
        "PATCH",
        &format!("/v1/journals/{id}"),
        Some(updated),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["description"], json!("文房具（訂正）"));
    assert_eq!(body["lines"][0]["amount"], json!(1300));

    let (status, _, audit) =
        authed(&app.app, "GET", &format!("/v1/journals/{id}/audit"), None).await;
    assert_eq!(status, StatusCode::OK);
    let entries = audit.as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["action"], json!("update"));
    assert_eq!(entries[0]["reason"], json!("金額訂正"));
    assert_eq!(entries[0]["before"]["description"], json!("文房具"));
    assert_eq!(entries[0]["after"]["description"], json!("文房具（訂正）"));
    assert!(entries[0]["created_at"].as_str().unwrap().len() >= 20);

    let (status, _, _) = authed(
        &app.app,
        "DELETE",
        &format!("/v1/journals/{id}?reason=誤り"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, body) = authed(&app.app, "GET", &format!("/v1/journals/{id}"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));
    let (status, _, _) = authed(&app.app, "GET", &format!("/v1/journals/{id}/audit"), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let stored = app.db.journal_audit(id).unwrap();
    assert_eq!(stored.len(), 2);
    assert_eq!(stored[1].reason.as_deref(), Some("誤り"));

    // 締め切った年度では書き込みが 409。
    let (status, _, _) = authed(
        &app.app,
        "PATCH",
        "/v1/fiscal-years/2025",
        Some(json!({"status": "closed"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let closed_body = journal_body("2025-09-01", "締め後", "5211", "1111", 100);
    let (status, _, body) = authed(&app.app, "POST", "/v1/journals", Some(closed_body)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], json!("conflict"));
    let (status, _, _) = authed(
        &app.app,
        "PATCH",
        "/v1/fiscal-years/2025",
        Some(json!({"status": "open"})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let open_body = journal_body("2025-09-01", "再開後", "5211", "1111", 100);
    let (status, _, _) = authed(&app.app, "POST", "/v1/journals", Some(open_body)).await;
    assert_eq!(status, StatusCode::CREATED);
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "決算書 5 種の値を 1 テストで確認する"
)]
async fn reports_and_invariants() {
    let app = setup();
    let year = TaxYear::new(2025).unwrap();
    app.db
        .set_opening_balances(
            year,
            &[
                OpeningBalance {
                    fiscal_year: year,
                    account_code: "1111".to_owned(),
                    side: Side::Debit,
                    amount: Yen::new(100_000),
                },
                OpeningBalance {
                    fiscal_year: year,
                    account_code: "3111".to_owned(),
                    side: Side::Credit,
                    amount: Yen::new(100_000),
                },
            ],
        )
        .unwrap();

    for (date, description, debit, credit, amount) in [
        ("2025-08-01", "売上", "1111", "4111", 50_000),
        ("2025-08-02", "消耗品", "5211", "1111", 20_000),
    ] {
        let (status, _, _) = authed(
            &app.app,
            "POST",
            "/v1/journals",
            Some(journal_body(date, description, debit, credit, amount)),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
    }

    let (status, _, tb) = authed(
        &app.app,
        "GET",
        "/v1/reports/trial-balance?fiscal_year=2025",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(tb["total_debit"], json!(150_000));
    assert_eq!(tb["total_credit"], json!(150_000));
    assert_eq!(tb["total_debit"], tb["total_credit"]);
    let rows = tb["rows"].as_array().unwrap();
    assert!(rows.iter().any(
        |row| row["account"]["code"] == json!("1111") && row["closing_debit"] == json!(130_000)
    ));

    let (status, _, pl) = authed(&app.app, "GET", "/v1/reports/pl?fiscal_year=2025", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(pl["total_revenue"], json!(50_000));
    assert_eq!(pl["total_expense"], json!(20_000));
    assert_eq!(pl["net_income"], json!(30_000));

    let (status, _, bs) = authed(&app.app, "GET", "/v1/reports/bs?fiscal_year=2025", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bs["total_assets"], json!(130_000));
    assert_eq!(bs["total_liabilities"], json!(0));
    assert_eq!(bs["total_equity"], json!(100_000));
    assert_eq!(bs["net_income"], json!(30_000));
    assert_eq!(bs["total_liabilities_and_equity"], json!(130_000));
    assert_eq!(bs["total_assets"], bs["total_liabilities_and_equity"]);

    let (status, _, gl) = authed(
        &app.app,
        "GET",
        "/v1/reports/general-ledger?fiscal_year=2025&account_code=1111",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(gl["account"]["code"], json!("1111"));
    assert_eq!(gl["opening"]["amount"], json!(100_000));
    assert_eq!(gl["opening"]["side"], json!("debit"));
    assert_eq!(gl["entries"].as_array().unwrap().len(), 2);
    assert_eq!(gl["closing_balance"], json!(130_000));

    let (status, _, book) = authed(
        &app.app,
        "GET",
        "/v1/reports/journal-book?fiscal_year=2025",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(book["journals"].as_array().unwrap().len(), 2);
    assert_eq!(book["total_debit"], json!(70_000));
    assert_eq!(book["total_credit"], json!(70_000));

    for uri in [
        "/v1/reports/trial-balance",
        "/v1/reports/pl",
        "/v1/reports/bs",
        "/v1/reports/journal-book",
        "/v1/reports/general-ledger?fiscal_year=2025",
        "/v1/reports/trial-balance?fiscal_year=abc",
    ] {
        let (status, _, body) = authed(&app.app, "GET", uri, None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(body["error"]["code"], json!("invalid_request"), "{uri}");
    }
    let (status, _, body) = authed(
        &app.app,
        "GET",
        "/v1/reports/trial-balance?fiscal_year=2024",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));
    let (status, _, body) = authed(
        &app.app,
        "GET",
        "/v1/reports/general-ledger?fiscal_year=2025&account_code=9999",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));
}

#[tokio::test]
async fn fallback_and_method_not_allowed() {
    let app = setup();
    let (status, _, body) = authed(&app.app, "GET", "/v1/does-not-exist", None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], json!("not_found"));

    let (status, _, body) = call(&app.app, "GET", "/v1/does-not-exist", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], json!("unauthorized"));

    let (status, _, _) = authed(&app.app, "PUT", "/v1/accounts", Some(json!({}))).await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn serve_healthz_smoke() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let app = setup();
    let config = ApiConfig::new(TOKEN).unwrap();
    let state = ApiState::new(Arc::clone(&app.db), config);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move { serve(listener, state).await });
    let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut buffer = Vec::new();
    stream.read_to_end(&mut buffer).await.unwrap();
    let text = String::from_utf8_lossy(&buffer);
    assert!(text.starts_with("HTTP/1.1 200"), "response: {text}");
    assert!(text.contains("{\"status\":\"ok\"}"), "response: {text}");
    handle.abort();
}
