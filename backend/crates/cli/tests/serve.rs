//! `choai serve` の CLI 統合テスト（実 TCP で起動して HTTP で確認する）。

#![allow(clippy::unwrap_used, reason = "テストでは unwrap で失敗を表す")]
#![allow(
    clippy::too_many_lines,
    reason = "1 テストで serve のシナリオを通して確認する"
)]

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use choai_store::Db;
use serde_json::json;
use tempfile::TempDir;

/// `free_addr` はポートを一度解放してから子プロセスに渡すため、並行実行時に
/// 別テストと同じポートが割り当てられる。サーバーを起動するテストは直列化する。
static SERVE_TEST_LOCK: Mutex<()> = Mutex::new(());

struct HttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

fn temp_db() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("choai.db");
    let db = Db::open(&path).unwrap();
    drop(db);
    (dir, path)
}

fn free_addr() -> SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap()
}

fn spawn_serve(db: &Path, token_file: &Path, addr: SocketAddr, extra: &[&str]) -> Child {
    let mut command = Command::new(env!("CARGO_BIN_EXE_choai"));
    command.args([
        "serve",
        "--db",
        db.to_str().unwrap(),
        "--token-file",
        token_file.to_str().unwrap(),
        "--bind",
        &addr.to_string(),
    ]);
    command.args(extra);
    command
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

fn wait_ready(child: &mut Child, addr: SocketAddr) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Ok(Some(status)) = child.try_wait() {
            let mut stderr = String::new();
            if let Some(mut pipe) = child.stderr.take() {
                let _ = pipe.read_to_string(&mut stderr);
            }
            panic!("serve exited early: {status}; stderr: {stderr}");
        }
        if TcpStream::connect_timeout(&addr, Duration::from_millis(100)).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    panic!("serve did not listen on {addr}");
}

fn stop(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> HttpResponse {
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut raw = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (name, value) in headers {
        let _ = write!(raw, "{name}: {value}\r\n");
    }
    if let Some(body) = body {
        raw.push_str("Content-Type: application/json\r\n");
        let _ = write!(raw, "Content-Length: {}\r\n", body.len());
    }
    raw.push_str("\r\n");
    if let Some(body) = body {
        raw.push_str(body);
    }
    stream.write_all(raw.as_bytes()).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let text = String::from_utf8_lossy(&response).into_owned();
    let (head, body) = text.split_once("\r\n\r\n").unwrap_or((&text, ""));
    let mut lines = head.lines();
    let status = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse::<u16>().ok())
        .unwrap_or(0);
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    HttpResponse {
        status,
        headers,
        body: body.to_owned(),
    }
}

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

fn read_token(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap().trim().to_owned()
}

#[test]
fn serve_health_api_token_and_static() {
    let _guard = SERVE_TEST_LOCK.lock().unwrap();
    let (_dir, db) = temp_db();
    let static_dir = TempDir::new().unwrap();
    std::fs::write(
        static_dir.path().join("index.html"),
        "<html>SPA-INDEX</html>",
    )
    .unwrap();
    std::fs::create_dir_all(static_dir.path().join("assets")).unwrap();
    std::fs::write(
        static_dir.path().join("assets/app.js"),
        "console.log('JS-ASSET');",
    )
    .unwrap();
    let token_dir = TempDir::new().unwrap();
    let token_file = token_dir.path().join("token");
    let addr = free_addr();

    let mut child = spawn_serve(
        &db,
        &token_file,
        addr,
        &["--static-dir", static_dir.path().to_str().unwrap()],
    );
    wait_ready(&mut child, addr);

    let token = read_token(&token_file);
    assert_eq!(token.len(), 64, "token must be 64 hex chars: {token:?}");
    assert!(token.chars().all(|ch| ch.is_ascii_hexdigit()));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&token_file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "token file mode");
    }

    let health = request(addr, "GET", "/healthz", &[], None);
    assert_eq!(health.status, 200);
    assert!(health.body.contains("ok"), "{}", health.body);

    let index = request(addr, "GET", "/", &[], None);
    assert_eq!(index.status, 200);
    assert!(index.body.contains("SPA-INDEX"), "{}", index.body);
    assert!(
        index
            .headers
            .iter()
            .any(|(name, value)| name == "content-type" && value.starts_with("text/html")),
        "{:?}",
        index.headers
    );

    let spa = request(addr, "GET", "/dashboard/settings", &[], None);
    assert_eq!(spa.status, 200);
    assert!(spa.body.contains("SPA-INDEX"));

    let asset = request(addr, "GET", "/assets/app.js", &[], None);
    assert_eq!(asset.status, 200);
    assert!(asset.body.contains("JS-ASSET"));

    let traversal = request(addr, "GET", "/a/../secret", &[], None);
    assert_eq!(traversal.status, 400, "{}", traversal.body);
    assert!(traversal.body.contains("invalid_request"));

    let unauth_api = request(addr, "GET", "/v1/fiscal-years", &[], None);
    assert_eq!(unauth_api.status, 401);
    let auth_header = bearer(&token);
    let api = request(
        addr,
        "GET",
        "/v1/fiscal-years",
        &[("Authorization", &auth_header)],
        None,
    );
    assert_eq!(api.status, 200, "{}", api.body);
    assert_eq!(api.body, "[]");

    let method = request(addr, "POST", "/", &[], Some("{}"));
    assert_eq!(method.status, 405, "{}", method.body);

    let api_404 = request(
        addr,
        "GET",
        "/v1/does-not-exist",
        &[("Authorization", &auth_header)],
        None,
    );
    assert_eq!(api_404.status, 404);

    let mcp_disabled = request(
        addr,
        "POST",
        "/mcp",
        &[("Authorization", &auth_header)],
        Some("{}"),
    );
    assert_eq!(mcp_disabled.status, 404);

    stop(&mut child);

    // 同じトークンファイルで再起動でき、静的配信なしでは / が認証必須に戻る。
    let mut child = spawn_serve(&db, &token_file, addr, &[]);
    wait_ready(&mut child, addr);
    assert_eq!(read_token(&token_file), token);
    let api = request(
        addr,
        "GET",
        "/v1/fiscal-years",
        &[("Authorization", &auth_header)],
        None,
    );
    assert_eq!(api.status, 200);
    let root = request(addr, "GET", "/", &[], None);
    assert_eq!(root.status, 401);
    stop(&mut child);
}

#[test]
fn serve_mcp_http_requires_auth_and_initializes() {
    let _guard = SERVE_TEST_LOCK.lock().unwrap();
    let (_dir, db) = temp_db();
    let token_dir = TempDir::new().unwrap();
    let token_file = token_dir.path().join("token");
    let addr = free_addr();
    let mut child = spawn_serve(&db, &token_file, addr, &["--mcp-http"]);
    wait_ready(&mut child, addr);
    let token = read_token(&token_file);
    let auth_header = bearer(&token);
    let initialize = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": {"name": "choai-test", "version": "0.1"}
        }
    })
    .to_string();

    let unauthenticated = request(addr, "POST", "/mcp", &[], Some(&initialize));
    assert_eq!(unauthenticated.status, 401, "{}", unauthenticated.body);

    let response = request(
        addr,
        "POST",
        "/mcp",
        &[
            ("Authorization", &auth_header),
            ("Accept", "application/json, text/event-stream"),
        ],
        Some(&initialize),
    );
    assert_eq!(response.status, 200, "{}", response.body);
    assert!(response.body.contains("choai"), "{}", response.body);
    stop(&mut child);
}

#[test]
fn serve_configuration_errors_exit_two() {
    let (_dir, db) = temp_db();
    let token_dir = TempDir::new().unwrap();
    let token_file = token_dir.path().join("token");

    let missing_token = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args(["serve", "--db", db.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(missing_token.status.code(), Some(2));

    let missing_db = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args([
            "serve",
            "--token-file",
            token_file.to_str().unwrap(),
            "--bind",
            "127.0.0.1:0",
        ])
        .output()
        .unwrap();
    assert_eq!(missing_db.status.code(), Some(2));

    let bad_bind = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args([
            "serve",
            "--db",
            db.to_str().unwrap(),
            "--token-file",
            token_file.to_str().unwrap(),
            "--bind",
            "not-an-address",
        ])
        .output()
        .unwrap();
    assert_eq!(bad_bind.status.code(), Some(2));

    std::fs::write(&token_file, "short\n").unwrap();
    let short_token = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args([
            "serve",
            "--db",
            db.to_str().unwrap(),
            "--token-file",
            token_file.to_str().unwrap(),
            "--bind",
            "127.0.0.1:0",
        ])
        .output()
        .unwrap();
    assert_eq!(short_token.status.code(), Some(2));

    let missing_static: Output = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args([
            "serve",
            "--db",
            db.to_str().unwrap(),
            "--token-file",
            token_file.to_str().unwrap(),
            "--static-dir",
            "/nonexistent/choai/static",
        ])
        .output()
        .unwrap();
    assert_eq!(missing_static.status.code(), Some(2));
}
