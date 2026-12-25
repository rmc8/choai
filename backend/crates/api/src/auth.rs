//! Bearer トークン認証。

use axum::extract::{Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::response::Response;

use crate::ApiState;
use crate::error::ApiError;

/// リクエストの認証ミドルウェア。`/healthz` 以外は `Authorization: Bearer <token>` を要求する。
pub(crate) async fn require_bearer(
    State(state): State<ApiState>,
    request: Request,
    next: Next,
) -> Response {
    let path = request.uri().path();
    if path == "/healthz" {
        return next.run(request).await;
    }
    if state.static_site.is_some() && !crate::is_api_path(path) {
        return next.run(request).await;
    }
    let provided = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    match provided {
        Some(token) if token_matches(token.as_bytes(), state.config.token().as_bytes()) => {
            next.run(request).await
        }
        _ => {
            let mut response = ApiError::Unauthorized.into_response();
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
            response
        }
    }
}

/// 長さ一致時に早期 return しない比較。
fn token_matches(provided: &[u8], expected: &[u8]) -> bool {
    let mut difference = u8::from(provided.len() != expected.len());
    let max_len = provided.len().max(expected.len());
    for index in 0..max_len {
        let a = provided.get(index).copied().unwrap_or(0);
        let b = expected.get(index).copied().unwrap_or(0);
        difference |= a ^ b;
    }
    difference == 0
}

use axum::response::IntoResponse as _;

#[cfg(test)]
mod tests {
    use super::token_matches;

    #[test]
    fn compares_tokens() {
        assert!(token_matches(b"abc", b"abc"));
        assert!(!token_matches(b"abc", b"abd"));
        assert!(!token_matches(b"abc", b"abcd"));
        assert!(!token_matches(b"", b"a"));
        assert!(token_matches(b"", b""));
    }
}
