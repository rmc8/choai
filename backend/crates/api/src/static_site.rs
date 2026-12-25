//! SPA の静的ファイル配信（`choai serve --static-dir`）。

use std::path::{Component, Path, PathBuf};

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::{Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

use crate::ApiState;
use crate::dto::{ErrorBody, ErrorEnvelope};
use crate::error::ApiError;
use crate::is_api_path;

/// SPA の `index.html` に付ける CSP。`connect-src 'self'` で `/v1` と同一オリジンのみに
/// 接続を限り、外部スクリプト・画像・フレームを拒否する（SvelteKit のインライン起動
/// スクリプトとインラインの style 属性のために `'unsafe-inline'` は許可）。
pub(crate) const SPA_CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline'; \
    style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; \
    connect-src 'self'; object-src 'none'; base-uri 'self'; form-action 'self'; \
    frame-ancestors 'none'";

fn json_error(status: StatusCode, code: &'static str, message: &str) -> Response {
    (
        status,
        Json(ErrorEnvelope {
            error: ErrorBody {
                code,
                message: message.to_owned(),
                details: None,
            },
        }),
    )
        .into_response()
}

fn content_type(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn safe_relative_path(path: &str) -> Option<PathBuf> {
    if path.contains('\\') {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    for encoded in ["%2e", "%2f", "%5c", "%00"] {
        if lower.contains(encoded) {
            return None;
        }
    }
    let mut relative = PathBuf::new();
    for segment in path.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return None;
        }
        relative.push(segment);
    }
    if relative.as_os_str().is_empty() || path.ends_with('/') {
        relative.push("index.html");
    }
    if !relative
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return None;
    }
    Some(relative)
}

fn file_response(path: &Path, bytes: Vec<u8>, method: &Method) -> Response {
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type(path))
        .header(header::CONTENT_LENGTH, bytes.len().to_string());
    if path.file_name().and_then(|name| name.to_str()) == Some("index.html") {
        builder = builder
            .header(header::CACHE_CONTROL, "no-cache")
            .header(header::CONTENT_SECURITY_POLICY, SPA_CSP);
    } else if path
        .to_str()
        .is_some_and(|value| value.starts_with("_app/immutable/"))
    {
        builder = builder.header(header::CACHE_CONTROL, "public, max-age=31536000, immutable");
    }
    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from(bytes)
    };
    match builder.body(body) {
        Ok(response) => response,
        Err(_) => ApiError::Internal.into_response(),
    }
}

async fn serve_index(root: &Path, method: &Method) -> Response {
    let index = root.join("index.html");
    match tokio::fs::read(&index).await {
        Ok(bytes) => file_response(Path::new("index.html"), bytes, method),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => json_error(
            StatusCode::NOT_FOUND,
            "not_found",
            "静的ファイルが見つかりません",
        ),
        Err(_) => ApiError::Internal.into_response(),
    }
}

/// ルーターのフォールバック。静的配信ディレクトリがあれば SPA として返す。
pub(crate) async fn fallback(State(state): State<ApiState>, method: Method, uri: Uri) -> Response {
    let Some(root) = state.static_site.clone() else {
        return ApiError::NotFound("ルートが見つかりません".to_owned()).into_response();
    };
    if is_api_path(uri.path()) {
        return json_error(StatusCode::NOT_FOUND, "not_found", "ルートが見つかりません");
    }
    if method != Method::GET && method != Method::HEAD {
        return json_error(
            StatusCode::METHOD_NOT_ALLOWED,
            "method_not_allowed",
            "静的ファイルは GET / HEAD のみ受け付けます",
        );
    }
    let Some(relative) = safe_relative_path(uri.path()) else {
        return json_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "静的ファイルのパスが不正です",
        );
    };
    let full = root.join(&relative);
    match tokio::fs::read(&full).await {
        Ok(bytes) => file_response(&relative, bytes, &method),
        Err(err)
            if err.kind() == std::io::ErrorKind::NotFound
                || err.kind() == std::io::ErrorKind::IsADirectory =>
        {
            if looks_like_asset(uri.path()) {
                json_error(
                    StatusCode::NOT_FOUND,
                    "not_found",
                    "静的ファイルが見つかりません",
                )
            } else {
                serve_index(&root, &method).await
            }
        }
        Err(_) => ApiError::Internal.into_response(),
    }
}

/// 要求パスの末尾が拡張子を持つ静的アセットか。拡張子付きの未発見パスは SPA の
/// `index.html` ではなく 404 を返す（古いハッシュ付き JS の MIME エラーを避ける）。
fn looks_like_asset(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'))
}
