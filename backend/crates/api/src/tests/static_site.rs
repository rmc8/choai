//! 静的 SPA 配信・認証範囲・`/mcp` マウントの統合テスト。

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::json;
use tempfile::TempDir;
use tower::ServiceExt;

use super::{TOKEN, call, setup};
use crate::{ApiConfig, ApiState, RouterOptions, router_with_options};

fn app_with_options(app: &super::TestApp, options: RouterOptions) -> Router {
    let state = ApiState::new(Arc::clone(&app.db), ApiConfig::new(TOKEN).unwrap());
    router_with_options(state, options)
}

fn static_site() -> TempDir {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("index.html"), "<html>choai-spa</html>").unwrap();
    std::fs::create_dir_all(dir.path().join("assets")).unwrap();
    std::fs::write(dir.path().join("assets/app.js"), "console.log('choai');").unwrap();
    std::fs::create_dir_all(dir.path().join("_app/immutable")).unwrap();
    std::fs::write(
        dir.path().join("_app/immutable/chunk.js"),
        "console.log('hashed-asset-payload');\n".repeat(20),
    )
    .unwrap();
    dir
}

#[tokio::test]
async fn static_site_serves_spa_and_keeps_api_protected() {
    let app = setup();
    let dir = static_site();
    let router = app_with_options(
        &app,
        RouterOptions {
            static_dir: Some(dir.path().to_path_buf()),
            mcp_http: false,
        },
    );

    // 認証なしで index.html。
    let (status, headers, body) = call(&router, "GET", "/", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!("<html>choai-spa</html>"));
    assert!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/html")),
        "content-type"
    );
    assert!(
        headers
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok())
            == Some("no-cache"),
        "index must be no-cache"
    );
    assert!(
        headers
            .get(header::CONTENT_SECURITY_POLICY)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("default-src 'self'")),
        "index must carry CSP"
    );

    // 静的アセット。
    let (status, headers, body) = call(&router, "GET", "/assets/app.js", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!("console.log('choai');"));
    assert!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/javascript")),
        "js content-type"
    );

    // ハッシュ付き不変アセットは長期キャッシュ。
    let (status, headers, body) =
        call(&router, "GET", "/_app/immutable/chunk.js", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(
        body,
        json!("console.log('hashed-asset-payload');\n".repeat(20))
    );
    assert_eq!(
        headers
            .get(header::CACHE_CONTROL)
            .and_then(|value| value.to_str().ok()),
        Some("public, max-age=31536000, immutable")
    );

    // Accept-Encoding: gzip で圧縮される。
    let request = Request::builder()
        .method("GET")
        .uri("/_app/immutable/chunk.js")
        .header(header::ACCEPT_ENCODING, "gzip")
        .body(Body::empty())
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_ENCODING)
            .and_then(|value| value.to_str().ok()),
        Some("gzip")
    );
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(!bytes.is_empty());

    // SPA の未知パスは index.html へフォールバック（末尾スラッシュも同様）。
    let (status, _, body) = call(&router, "GET", "/dashboard/settings", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!("<html>choai-spa</html>"));
    let (status, _, body) = call(&router, "GET", "/dashboard/", None, None).await;
    assert_eq!(status, 200);
    assert_eq!(body, json!("<html>choai-spa</html>"));

    // 拡張子付きの未知アセットは index.html ではなく 404。
    let (status, _, body) = call(&router, "GET", "/assets/missing.js", None, None).await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));

    // パストラバーサルは 400。
    for path in ["/a/../secret", "/..%2fsecret", "/%2e%2e/secret"] {
        let (status, _, body) = call(&router, "GET", path, None, None).await;
        assert_eq!(status, 400, "{path}: {body}");
        assert_eq!(body["error"]["code"], json!("invalid_request"));
    }

    // HEAD は本文なしで 200。
    let (status, headers, _) = call(&router, "HEAD", "/", None, None).await;
    assert_eq!(status, 200);
    assert!(
        headers
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.starts_with("text/html")),
        "head content-type"
    );

    // 静的配信でも API は認証必須。
    let (status, _, _) = call(&router, "GET", "/v1/fiscal-years", None, None).await;
    assert_eq!(status, 401);
    let (status, _, body) = call(&router, "GET", "/v1/fiscal-years", Some(TOKEN), None).await;
    assert_eq!(status, 200);
    assert_eq!(body[0]["year"], json!(2025));

    // API の未知ルートは静的配信へフォールバックせず JSON 404。
    let (status, _, body) = call(&router, "GET", "/v1/does-not-exist", Some(TOKEN), None).await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));

    // 非 API の POST は 405。
    let (status, _, body) = call(&router, "POST", "/", None, Some(json!({}))).await;
    assert_eq!(status, 405);
    assert_eq!(body["error"]["code"], json!("method_not_allowed"));

    // --mcp-http 無効時は /mcp は存在しない（認証ありで 404）。
    let (status, _, _) = call(&router, "POST", "/mcp", Some(TOKEN), Some(json!({}))).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn static_site_without_index_returns_404() {
    let app = setup();
    let dir = TempDir::new().unwrap();
    let router = app_with_options(
        &app,
        RouterOptions {
            static_dir: Some(dir.path().to_path_buf()),
            mcp_http: false,
        },
    );
    let (status, _, body) = call(&router, "GET", "/", None, None).await;
    assert_eq!(status, 404);
    assert_eq!(body["error"]["code"], json!("not_found"));
}

#[tokio::test]
async fn default_router_keeps_unknown_path_unauthorized() {
    let app = setup();
    let (status, _, body) = call(&app.app, "GET", "/", None, None).await;
    assert_eq!(status, 401);
    assert_eq!(body["error"]["code"], json!("unauthorized"));
    let (status, _, _) = call(&app.app, "POST", "/mcp", Some(TOKEN), Some(json!({}))).await;
    assert_eq!(status, 404);
}

#[tokio::test]
async fn mcp_http_mount_requires_auth_and_handles_initialize() {
    let app = setup();
    let router = app_with_options(
        &app,
        RouterOptions {
            static_dir: None,
            mcp_http: true,
        },
    );

    let (status, _, body) = call(&router, "POST", "/mcp", None, Some(json!({}))).await;
    assert_eq!(status, 401);
    assert_eq!(body["error"]["code"], json!("unauthorized"));

    let initialize = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "choai-test", "version": "0.1"}
        }
    });
    let request = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header(header::HOST, "localhost")
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::ACCEPT, "application/json, text/event-stream")
        .body(Body::from(serde_json::to_vec(&initialize).unwrap()))
        .unwrap();
    let response = router.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(status, StatusCode::OK, "body: {text}");
    assert!(text.contains("choai"), "initialize response: {text}");
}
