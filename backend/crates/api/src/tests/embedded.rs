//! 埋め込みサーバー（`embedded`）とトークンファイルのテスト。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]

use std::path::Path;
use std::time::Duration;

use crate::embedded::{EmbeddedServer, TokenFile, TokenFileError};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;

fn temp_static_site() -> TempDir {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("index.html"), "<html>choai-desktop</html>").unwrap();
    dir
}

async fn http_get(addr: std::net::SocketAddr, path: &str, token: Option<&str>) -> (String, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let auth = token.map_or_else(String::new, |token| {
        format!("Authorization: Bearer {token}\r\n")
    });
    let request =
        format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n{auth}Connection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut buffer = Vec::new();
    stream.read_to_end(&mut buffer).await.unwrap();
    let text = String::from_utf8_lossy(&buffer).into_owned();
    let (head, body) = text
        .split_once("\r\n\r\n")
        .map_or((text.as_str(), ""), |(head, body)| (head, body));
    (head.to_owned(), body.to_owned())
}

#[test]
fn token_file_creates_with_0600_and_reloads() {
    let dir = TempDir::new().unwrap();
    let file = TokenFile::new(dir.path().join("token"));

    let token = file.load_or_create().unwrap();
    assert_eq!(token.len(), 64, "token must be 64 hex chars: {token:?}");
    assert!(token.chars().all(|ch| ch.is_ascii_hexdigit()));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(file.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "token file mode");
    }

    let stored = std::fs::read_to_string(file.path()).unwrap();
    assert_eq!(stored.trim(), token);
    assert_eq!(file.load_or_create().unwrap(), token);
}

#[test]
fn token_file_trims_whitespace_and_rejects_empty() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("token");
    let file = TokenFile::new(&path);

    std::fs::write(&path, "  custom-token-0123456789abcdef  \n").unwrap();
    assert_eq!(
        file.load_or_create().unwrap(),
        "custom-token-0123456789abcdef"
    );

    std::fs::write(&path, "  \n").unwrap();
    assert!(
        matches!(file.load_or_create(), Err(TokenFileError::Empty { .. })),
        "empty token file must be rejected"
    );
}

#[test]
fn token_file_missing_parent_dir_errors() {
    let dir = TempDir::new().unwrap();
    let file = TokenFile::new(dir.path().join("nope").join("token"));
    assert!(
        matches!(
            file.load_or_create(),
            Err(TokenFileError::ParentMissing { .. })
        ),
        "missing parent directory must be rejected"
    );
}

#[tokio::test]
async fn embedded_server_serves_health_spa_and_auth() {
    let data_dir = TempDir::new().unwrap();
    let static_dir = temp_static_site();

    let server = EmbeddedServer::start(data_dir.path(), static_dir.path()).unwrap();
    let addr = server.addr();
    assert_ne!(addr.port(), 0, "ephemeral port must be assigned");
    let token = server.token().to_owned();
    assert_eq!(token.len(), 64, "embedded token must be 64 hex chars");
    assert!(
        Path::new(&data_dir.path().join("choai.db")).exists(),
        "database must be created in data dir"
    );

    let (head, body) = http_get(addr, "/healthz", None).await;
    assert!(head.starts_with("HTTP/1.1 200"), "healthz head: {head}");
    assert!(body.contains("ok"), "healthz body: {body}");

    let (head, _) = http_get(addr, "/v1/fiscal-years", None).await;
    assert!(head.starts_with("HTTP/1.1 401"), "unauth head: {head}");

    let (head, body) = http_get(addr, "/v1/fiscal-years", Some(&token)).await;
    assert!(head.starts_with("HTTP/1.1 200"), "authed head: {head}");
    assert_eq!(body.trim(), "[]", "fresh fiscal years must be empty");

    let (head, body) = http_get(addr, "/", None).await;
    assert!(head.starts_with("HTTP/1.1 200"), "spa head: {head}");
    assert!(body.contains("choai-desktop"), "spa body: {body}");

    let (head, body) = http_get(addr, "/reports/deep/link", None).await;
    assert!(
        head.starts_with("HTTP/1.1 200"),
        "spa fallback head: {head}"
    );
    assert!(body.contains("choai-desktop"), "spa fallback body: {body}");

    // `/mcp` はデスクトップでは無効（認証済みでも未マウントで 404）。
    let (head, _) = http_get(addr, "/mcp", Some(&token)).await;
    assert!(
        head.starts_with("HTTP/1.1 404"),
        "mcp should be absent: {head}"
    );

    server.shutdown().unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(
        TcpStream::connect(addr).await.is_err(),
        "server must stop accepting connections after shutdown"
    );
}

#[tokio::test]
async fn embedded_server_handles_missing_static_dir_and_redacts_token() {
    let data_dir = TempDir::new().unwrap();
    let missing_static = data_dir.path().join("missing-static");
    // 静的ディレクトリが無くてもサーバー自体は起動し、静的リクエストは 404 になる。
    let server = EmbeddedServer::start(data_dir.path(), &missing_static).unwrap();
    let token = server.token().to_owned();
    let (head, _) = http_get(server.addr(), "/", None).await;
    assert!(
        head.starts_with("HTTP/1.1 404"),
        "missing static dir head: {head}"
    );
    let debug = format!("{server:?}");
    assert!(!debug.contains(&token), "debug must redact token: {debug}");
    assert!(!debug.contains("token") || debug.contains("<redacted>"));
    server.shutdown().unwrap();
}
