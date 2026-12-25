//! `choai` の Tauri v2 デスクトップシェル。
//!
//! プロセス内（専用スレッド）で `choai-api` の埋め込みサーバーを loopback に起動し、
//! OS 標準の `WebView` で同じビルド済み SPA を same-origin で開く。トークンは `WebView` の
//! 初期化スクリプトで `window.__CHOAI_DESKTOP__` に渡し、フロントの起動時に消費される。

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Mutex;

use choai_api::embedded::{EmbeddedError, EmbeddedServer};
use tauri::{Manager as _, RunEvent, WebviewUrl, WebviewWindowBuilder};

/// 埋め込みサーバーを管理する状態（終了時に取り出して shutdown する）。
struct ServerState(Mutex<Option<EmbeddedServer>>);

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AppResult<()> {
    let app = tauri::Builder::default()
        .setup(|app| {
            let data_dir = resolve_data_dir(app)?;
            prepare_data_dir(&data_dir)?;
            let static_dir = resolve_static_dir(app)?;
            let server = EmbeddedServer::start(&data_dir, &static_dir)?;
            let url: tauri::Url = format!("http://{}/", server.addr()).parse()?;
            let script = format!(
                "window.__CHOAI_DESKTOP__ = Object.freeze({{ token: {} }});",
                serde_json::to_string(server.token())?
            );
            app.manage(ServerState(Mutex::new(Some(server))));
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("choai")
                .inner_size(1280.0, 800.0)
                .min_inner_size(960.0, 640.0)
                .initialization_script(&script)
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!())?;

    app.run(|handle, event| {
        if matches!(event, RunEvent::ExitRequested { .. } | RunEvent::Exit) {
            shutdown_server(handle);
        }
    });
    Ok(())
}

/// データディレクトリを決める。`CHOAI_DATA_DIR` があれば優先し、無ければ OS 標準の
/// アプリデータディレクトリ（`jp.choai.desktop`）。
fn resolve_data_dir(app: &tauri::App) -> AppResult<PathBuf> {
    if let Some(dir) = std::env::var_os("CHOAI_DATA_DIR").filter(|value| !value.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    Ok(app.path().app_data_dir()?)
}

/// データディレクトリを作成し、Unix では 0700 にする。
fn prepare_data_dir(dir: &std::path::Path) -> AppResult<()> {
    std::fs::create_dir_all(dir).map_err(|source| EmbeddedError::CreateDataDir {
        path: dir.to_path_buf(),
        source,
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// SPA のビルド成果物ディレクトリを決める。同梱リソース（`web`）を優先し、
/// 開発実行ではリポジトリの `frontend/build` にフォールバックする。
fn resolve_static_dir(app: &tauri::App) -> AppResult<PathBuf> {
    let bundled = app.path().resource_dir()?.join("web");
    if bundled.is_dir() {
        return Ok(bundled);
    }
    #[cfg(debug_assertions)]
    {
        let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../frontend/build");
        if dev.is_dir() {
            return Ok(dev);
        }
    }
    Err(format!(
        "SPA のビルド成果物が見つかりません（frontend/build を pnpm run build してから起動してください）: {}",
        bundled.display()
    )
    .into())
}

/// サーバーを 1 回だけ graceful shutdown する。
fn shutdown_server(handle: &tauri::AppHandle) {
    let Some(state) = handle.try_state::<ServerState>() else {
        return;
    };
    let Ok(mut guard) = state.0.lock() else {
        return;
    };
    if let Some(server) = guard.take() {
        let _ = server.shutdown();
    }
}
