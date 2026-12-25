//! API キー発行・認証・失効の統合テスト。

use std::sync::Arc;

use axum::http::StatusCode;
use choai_store::Db;
use serde_json::json;

use super::{TOKEN, authed, call, setup};
use crate::{ApiConfig, ApiState, RouterOptions, router_with_options};

#[tokio::test]
async fn api_key_lifecycle_and_auth() {
    let app = setup();
    let (status, _, body) = authed(&app.app, "GET", "/v1/api-keys", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([]));

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/api-keys",
        Some(json!({"name": "  MCPクライアント  "})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(body["api_key"]["name"], json!("MCPクライアント"));
    let plaintext = body["plaintext_key"].as_str().expect("plaintext key");
    assert!(plaintext.starts_with("choai_"));
    assert_eq!(plaintext.len(), "choai_".len() + 64);
    assert_eq!(body["api_key"]["key_prefix"], json!(&plaintext[..12]));
    assert!(body["api_key"].get("key_hash").is_none());
    let key_id = body["api_key"]["id"].as_i64().expect("id");

    // 発行したキーで通常のエンドポイントを認証できる。
    let (status, _, body) = call(&app.app, "GET", "/v1/fiscal-years", Some(plaintext), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!([{"year": 2025, "status": "open"}]));

    let (_, _, list) = authed(&app.app, "GET", "/v1/api-keys", None).await;
    assert_eq!(list.as_array().map(Vec::len), Some(1));
    assert_eq!(list[0]["id"], json!(key_id));
    assert!(list[0]["last_used_at"].is_string());
    assert!(list[0]["revoked_at"].is_null());
    assert!(list[0].get("key_hash").is_none());

    // 使用中のキーは失効できない。
    let (status, _, body) = call(
        &app.app,
        "DELETE",
        &format!("/v1/api-keys/{key_id}"),
        Some(plaintext),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    // マスタートークンからは失効できる。
    let (status, _, _) = call(
        &app.app,
        "DELETE",
        &format!("/v1/api-keys/{key_id}"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = call(&app.app, "GET", "/v1/fiscal-years", Some(plaintext), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (_, _, list) = authed(&app.app, "GET", "/v1/api-keys", None).await;
    assert!(list[0]["revoked_at"].is_string());

    // 失効済みでも再削除は成功（冪等）。存在しない ID は 404。
    let (status, _, _) = call(
        &app.app,
        "DELETE",
        &format!("/v1/api-keys/{key_id}"),
        Some(TOKEN),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = call(&app.app, "DELETE", "/v1/api-keys/999", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn api_key_name_validation() {
    let app = setup();
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/api-keys",
        Some(json!({"name": "   "})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], json!("invalid_request"));

    let (status, _, _) = authed(
        &app.app,
        "POST",
        "/v1/api-keys",
        Some(json!({"name": "x".repeat(121)})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn server_info_reports_mcp_http() {
    let app = setup();
    let (status, _, body) = authed(&app.app, "GET", "/v1/info", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"mcp_http": false}));

    let db = Arc::new(Db::open_in_memory().expect("db"));
    let state = ApiState::new(db, ApiConfig::new(TOKEN).expect("config"));
    let app = router_with_options(
        state,
        RouterOptions {
            static_dir: None,
            mcp_http: true,
        },
    );
    let (status, _, body) = call(&app, "GET", "/v1/info", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, json!({"mcp_http": true}));

    // マスタートークンのルーターでもキー発行は使える。
    let (status, _, _) = call(&app, "GET", "/v1/api-keys", Some(TOKEN), None).await;
    assert_eq!(status, StatusCode::OK);
}
