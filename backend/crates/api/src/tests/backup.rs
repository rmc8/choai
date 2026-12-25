//! バックアップ・エクスポート API の統合テスト。

use axum::http::header;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::authed;

#[tokio::test]
async fn backup_creates_file_and_rejects_conflicts() {
    let app = super::setup();
    let dir = TempDir::new().unwrap();
    let dest = dir.path().join("backup.db");
    let dest_text = dest.to_str().unwrap();

    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/backup",
        Some(json!({"dest": dest_text})),
    )
    .await;
    assert_eq!(status, 201, "body: {body}");
    assert_eq!(body["path"], json!(dest_text));
    assert!(dest.is_file());
    choai_store::check_backup(&dest).unwrap();

    // 同パス再実行は 409。
    let (status, _, body) = authed(
        &app.app,
        "POST",
        "/v1/backup",
        Some(json!({"dest": dest_text})),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(body["error"]["code"], json!("conflict"));

    // 相対パス・空は 400。
    for dest_value in ["relative.db", ""] {
        let (status, _, body) = authed(
            &app.app,
            "POST",
            "/v1/backup",
            Some(json!({"dest": dest_value})),
        )
        .await;
        assert_eq!(status, 400, "dest={dest_value}: {body}");
        assert_eq!(body["error"]["code"], json!("invalid_request"));
    }
}

#[tokio::test]
async fn export_json_returns_raw_export() {
    let app = super::setup();
    let expected = app.db.export_json().unwrap();
    let (status, headers, body) = authed(&app.app, "GET", "/v1/export/json", None).await;
    assert_eq!(status, 200);
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(
        content_type.starts_with("application/json"),
        "{content_type}"
    );
    let expected_value: Value = serde_json::from_str(&expected).unwrap();
    assert_eq!(body, expected_value);
}

#[tokio::test]
async fn export_csv_returns_raw_table() {
    let app = super::setup();
    let expected = app.db.export_table_csv("accounts").unwrap();
    let (status, headers, body) =
        authed(&app.app, "GET", "/v1/export/csv?table=accounts", None).await;
    assert_eq!(status, 200);
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    assert!(content_type.starts_with("text/csv"), "{content_type}");
    assert_eq!(body, Value::String(expected));

    for uri in [
        "/v1/export/csv",
        "/v1/export/csv?table=",
        "/v1/export/csv?table=does_not_exist",
    ] {
        let (status, _, body) = authed(&app.app, "GET", uri, None).await;
        assert_eq!(status, 400, "{uri}: {body}");
        assert_eq!(body["error"]["code"], json!("invalid_request"));
    }
}
