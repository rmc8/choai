//! 取込 API の統合テスト。

use base64::Engine as _;
use serde_json::{Value, json};

use super::{TOKEN, authed, call, setup};

const BANK_CSV: &str = "date,amount,description,counterparty\n\
                        2025/08/01,\"10,000\",売上,顧客A\n\
                        2025/08/02,-500,文房具,\n\
                        2025/08/02,-500,文房具,\n";

const SHIFT_JIS_CSV_B64: &str = "ZGF0ZSxhbW91bnQsZGVzY3JpcHRpb24sY291bnRlcnBhcnR5DQoyMDI1LzA5LzAxLDEyMDAslISP45P8i+AsjNqLcUINCg==";

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

fn bank_profile() -> Value {
    json!({
        "source": "bank_a",
        "kind": "bank_csv",
        "base_account": "1111",
        "base_side_for_positive": "debit",
        "positive_counter_account": "4111",
        "negative_counter_account": "5211",
        "positive_tax_category": "out_of_scope",
        "negative_tax_category": "taxable_purchase_10",
        "date_column": "date",
        "amount": {"layout": "signed", "column": "amount"},
        "description_column": "description",
        "counterparty_column": "counterparty",
        "header_rows": 1,
        "footer_rows": 0
    })
}

fn import_body(csv: &str, file_name: &str) -> Value {
    json!({
        "profile": bank_profile(),
        "file_name": file_name,
        "content_base64": b64(csv.as_bytes())
    })
}

#[tokio::test]
async fn preview_requires_auth_and_does_not_write_db() {
    let app = setup();
    let body = import_body(BANK_CSV, "bank.csv");

    let (status, _, payload) = call(
        &app.app,
        "POST",
        "/v1/import/csv/preview",
        None,
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED);
    assert_eq!(payload["error"]["code"], json!("unauthorized"));

    let (status, _, payload) = authed(&app.app, "POST", "/v1/import/csv/preview", Some(body)).await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(payload["source"], json!("bank_a"));
    assert_eq!(payload["kind"], json!("bank_csv"));
    assert_eq!(payload["file_name"], json!("bank.csv"));
    assert_eq!(payload["encoding"], json!("utf8"));
    assert_eq!(payload["rows_total"], json!(3));
    assert_eq!(
        payload["summary"],
        json!({"new": 2, "duplicate_existing": 0, "duplicate_in_file": 1, "invalid": 0})
    );
    let candidates = payload["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 3);
    let first = &candidates[0];
    assert_eq!(first["row_number"], json!(2));
    assert_eq!(first["date"], json!("2025-08-01"));
    assert_eq!(first["amount"], json!(10_000));
    assert_eq!(first["description"], json!("売上"));
    assert_eq!(first["counterparty"], json!("顧客A"));
    assert_eq!(first["status"], json!({"kind": "new"}));
    assert_eq!(first["content_hash"].as_str().unwrap().len(), 64);
    assert_eq!(
        first["journal"]["lines"],
        json!([
            {"side": "debit", "account_code": "1111", "amount": 10000, "tax_category": "out_of_scope"},
            {"side": "credit", "account_code": "4111", "amount": 10000, "tax_category": "out_of_scope"}
        ])
    );
    assert_eq!(first["journal"]["source"], json!("import:bank_a"));
    let second = &candidates[1];
    assert_eq!(second["status"], json!({"kind": "new"}));
    assert_eq!(second["journal"]["lines"][0]["account_code"], json!("5211"));
    assert_eq!(
        second["journal"]["lines"][0]["tax_category"],
        json!("taxable_purchase_10")
    );
    assert_eq!(
        candidates[2]["status"],
        json!({"kind": "duplicate_in_file"})
    );
    assert_eq!(candidates[2]["journal"]["description"], json!("文房具"));

    // preview は DB を変えない。
    assert_eq!(
        app.db
            .list_journals(choai_core::TaxYear::new(2025).unwrap())
            .unwrap()
            .len(),
        0
    );
    assert_eq!(app.db.list_import_sources().unwrap().len(), 0);
}

#[tokio::test]
async fn apply_records_journals_and_history() {
    let app = setup();
    let body = import_body(BANK_CSV, "bank.csv");
    let (status, _, result) = authed(&app.app, "POST", "/v1/import/csv", Some(body.clone())).await;
    assert_eq!(status, axum::http::StatusCode::OK);
    let import_id = result["import_id"].as_i64().unwrap();
    assert_eq!(result["rows_imported"], json!(2));
    assert_eq!(result["rows_duplicate"], json!(1));
    let journal_ids = result["journal_ids"].as_array().unwrap();
    assert_eq!(journal_ids.len(), 2);
    assert_eq!(result["preview"]["summary"]["new"], json!(2));
    assert_eq!(result["preview"]["file_sha256"].as_str().unwrap().len(), 64);

    let journals = app
        .db
        .list_journals(choai_core::TaxYear::new(2025).unwrap())
        .unwrap();
    assert_eq!(journals.len(), 2);
    assert_eq!(journals[0].source, "import:bank_a");
    assert_eq!(journals[0].description, "売上");

    let (status, _, sources) = authed(&app.app, "GET", "/v1/import/sources", None).await;
    assert_eq!(status, axum::http::StatusCode::OK);
    let list = sources.as_array().unwrap();
    assert_eq!(list.len(), 1);
    let record = &list[0];
    assert_eq!(record["id"], json!(import_id));
    assert_eq!(record["source"], json!("bank_a"));
    assert_eq!(record["kind"], json!("bank_csv"));
    assert_eq!(record["file_name"], json!("bank.csv"));
    assert_eq!(record["file_sha256"], result["preview"]["file_sha256"]);
    assert_eq!(record["rows_total"], json!(3));
    assert_eq!(record["rows_imported"], json!(2));
    assert_eq!(record["rows_duplicate"], json!(1));
    assert!(record["imported_at"].as_str().unwrap().len() >= 20);

    let (status, _, single) = authed(
        &app.app,
        "GET",
        &format!("/v1/import/sources/{import_id}"),
        None,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(&single, record);

    let (status, _, payload) = authed(&app.app, "GET", "/v1/import/sources/999", None).await;
    assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(payload["error"]["code"], json!("not_found"));
    let (status, _, payload) = authed(&app.app, "GET", "/v1/import/sources/0", None).await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(payload["error"]["code"], json!("invalid_request"));
    let (status, _, payload) = authed(&app.app, "GET", "/v1/import/sources/abc", None).await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(payload["error"]["code"], json!("invalid_request"));
}

#[tokio::test]
async fn reimport_conflicts_and_all_duplicate_second_file() {
    let app = setup();
    let body = import_body(BANK_CSV, "bank.csv");
    let (status, _, _) = authed(&app.app, "POST", "/v1/import/csv", Some(body.clone())).await;
    assert_eq!(status, axum::http::StatusCode::OK);

    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/import/csv/preview",
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(payload["error"]["code"], json!("conflict"));
    let (status, _, payload) = authed(&app.app, "POST", "/v1/import/csv", Some(body)).await;
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(payload["error"]["code"], json!("conflict"));

    // 改行だけ違う別ファイル（同じ内容）は全件重複で成功。
    let crlf = "date,amount,description,counterparty\r\n\
                2025/08/01,\"10,000\",売上,顧客A\r\n\
                2025/08/02,-500,文房具,\r\n\
                2025/08/02,-500,文房具,\r\n";
    let second = import_body(crlf, "bank2.csv");
    let (status, _, result) = authed(&app.app, "POST", "/v1/import/csv", Some(second)).await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(result["rows_imported"], json!(0));
    assert_eq!(result["rows_duplicate"], json!(3));
    assert_eq!(result["journal_ids"], json!([]));
    assert_eq!(
        result["preview"]["summary"],
        json!({"new": 0, "duplicate_existing": 3, "duplicate_in_file": 0, "invalid": 0})
    );
    assert_eq!(app.db.list_import_sources().unwrap().len(), 2);
    assert_eq!(
        app.db
            .list_journals(choai_core::TaxYear::new(2025).unwrap())
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn invalid_row_returns_details_and_rolls_back() {
    let app = setup();
    let csv = "date,amount,description,counterparty\n\
               2025/08/01,100,正常,\n\
               2025/99/01,200,異常,\n";
    let body = import_body(csv, "bad.csv");
    let (status, _, preview) = authed(
        &app.app,
        "POST",
        "/v1/import/csv/preview",
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(preview["summary"]["new"], json!(1));
    assert_eq!(preview["summary"]["invalid"], json!(1));

    let (status, _, payload) = authed(&app.app, "POST", "/v1/import/csv", Some(body)).await;
    assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(payload["error"]["code"], json!("validation_error"));
    assert!(
        payload["error"]["message"]
            .as_str()
            .unwrap()
            .contains("取り込めない行")
    );
    let details = payload["error"]["details"].as_array().unwrap();
    assert_eq!(details.len(), 1);
    assert_eq!(details[0]["row_number"], json!(3));
    assert!(details[0]["message"].as_str().unwrap().contains("日付"));
    assert_eq!(
        app.db
            .list_journals(choai_core::TaxYear::new(2025).unwrap())
            .unwrap()
            .len(),
        0
    );
    assert_eq!(app.db.list_import_sources().unwrap().len(), 0);
}

#[tokio::test]
async fn shift_jis_csv_is_applied() {
    let app = setup();
    let body = json!({
        "profile": bank_profile(),
        "file_name": "bank_sjis.csv",
        "content_base64": SHIFT_JIS_CSV_B64
    });
    let (status, _, result) = authed(&app.app, "POST", "/v1/import/csv", Some(body)).await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(result["preview"]["encoding"], json!("shift_jis"));
    assert_eq!(result["rows_imported"], json!(1));
    let journals = app
        .db
        .list_journals(choai_core::TaxYear::new(2025).unwrap())
        .unwrap();
    assert_eq!(journals[0].description, "売上入金");
    assert_eq!(journals[0].counterparty.as_deref(), Some("顧客B"));
}

#[tokio::test]
async fn request_errors_and_domain_failures() {
    let app = setup();
    let mut body = import_body(BANK_CSV, "bank.csv");

    // base64 不正。
    body["content_base64"] = json!("!!!");
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/import/csv/preview",
        Some(body.clone()),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(payload["error"]["code"], json!("invalid_request"));

    // 未知フィールド。
    let mut with_extra = import_body(BANK_CSV, "bank.csv");
    with_extra["extra"] = json!(true);
    let (status, _, payload) =
        authed(&app.app, "POST", "/v1/import/csv/preview", Some(with_extra)).await;
    assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(payload["error"]["code"], json!("invalid_request"));

    // プロファイル不正（口座コード）。
    let mut bad_profile = import_body(BANK_CSV, "bank.csv");
    bad_profile["profile"]["base_account"] = json!("9111");
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/import/csv/preview",
        Some(bad_profile),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(payload["error"]["code"], json!("validation_error"));

    // ファイル名が長すぎる。
    let long_name = "x".repeat(257);
    let bad_name = import_body(BANK_CSV, &long_name);
    let (status, _, payload) =
        authed(&app.app, "POST", "/v1/import/csv/preview", Some(bad_name)).await;
    assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(payload["error"]["code"], json!("validation_error"));

    // 年度が無い（2026 年の日付）。
    let csv_2026 = "date,amount,description,counterparty\n2026/01/01,100,未来,\n";
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/import/csv",
        Some(import_body(csv_2026, "future.csv")),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(payload["error"]["code"], json!("not_found"));

    // 勘定科目が無い（負の相手科目 5999）。
    let csv_negative = "date,amount,description,counterparty\n2025/08/01,-100,支出,\n";
    let mut bad_account = import_body(csv_negative, "missing_account.csv");
    bad_account["profile"]["negative_counter_account"] = json!("5999");
    let (status, _, payload) = authed(&app.app, "POST", "/v1/import/csv", Some(bad_account)).await;
    assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(payload["error"]["code"], json!("not_found"));
    assert_eq!(
        app.db
            .list_journals(choai_core::TaxYear::new(2025).unwrap())
            .unwrap()
            .len(),
        0
    );
    assert_eq!(app.db.list_import_sources().unwrap().len(), 0);

    // 締め切った年度。
    let (status, _, _) = authed(
        &app.app,
        "PATCH",
        "/v1/fiscal-years/2025",
        Some(json!({"status": "closed"})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK);
    let (status, _, payload) = authed(
        &app.app,
        "POST",
        "/v1/import/csv",
        Some(import_body(BANK_CSV, "closed.csv")),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CONFLICT);
    assert_eq!(payload["error"]["code"], json!("conflict"));
}

#[tokio::test]
async fn import_body_limit_is_larger_than_default() {
    let app = setup();
    let big = import_body("", "big.csv");
    let mut body = big;
    body["content_base64"] = json!("A".repeat(1_400_000));
    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/import/csv/preview",
        Some(body.clone()),
    )
    .await;
    assert_ne!(status, axum::http::StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);

    // 取込以外のルートは 1 MiB 上限のまま（末尾の空白まで読み切る本文で確認）。
    let _ = body;
    let mut raw = serde_json::to_vec(&json!({"year": 2026})).unwrap();
    raw.extend(std::iter::repeat_n(b' ', 1_100_000));
    let request = axum::http::Request::builder()
        .method(axum::http::Method::POST)
        .uri("/v1/fiscal-years")
        .header(axum::http::header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(axum::http::header::CONTENT_TYPE, "application/json")
        .body(axum::body::Body::from(raw))
        .unwrap();
    let response = tower::ServiceExt::oneshot(app.app.clone(), request)
        .await
        .unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::PAYLOAD_TOO_LARGE);
}
