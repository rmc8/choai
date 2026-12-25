//! Bearer トークン認証。

use axum::extract::{Request, State};
use axum::http::{HeaderValue, header};
use axum::middleware::Next;
use axum::response::{IntoResponse as _, Response};

use crate::ApiState;
use crate::api_keys::hash_token;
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
    if let Some(token) = provided {
        if token_matches(token.as_bytes(), state.config.token().as_bytes()) {
            return next.run(request).await;
        }
        let hash = hash_token(token);
        match state.db.find_active_api_key(&hash) {
            Ok(Some(key)) => {
                // 最終使用日時の更新は失敗しても認証を妨げない。
                let _ = state.db.touch_api_key_used(key.id);
                return next.run(request).await;
            }
            Ok(None) => {}
            Err(_) => return ApiError::Internal.into_response(),
        }
    }
    let mut response = ApiError::Unauthorized.into_response();
    response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    response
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
