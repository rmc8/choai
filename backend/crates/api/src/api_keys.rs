//! API キーの発行・一覧・失効と、その生成・ハッシュ。

use std::fmt::Write as _;

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header};
use sha2::{Digest, Sha256};

use crate::ApiState;
use crate::dto::{ApiKeyDto, CreateApiKey, CreatedApiKey};
use crate::error::ApiError;
use crate::handlers::{json_body, path_param, positive_id};

/// 発行する API キーの先頭に付ける識別子。
pub(crate) const API_KEY_PREFIX: &str = "choai_";

const PREFIX_VISIBLE_CHARS: usize = 12;
const TOKEN_RANDOM_BYTES: usize = 32;
const MAX_NAME_CHARS: usize = 120;

/// 発行したキーの平文・表示用プレフィックス・ハッシュ。
pub(crate) struct GeneratedApiKey {
    /// 発行時に一度だけ返す平文キー。
    pub(crate) plaintext: String,
    /// 一覧に出す先頭文字列。
    pub(crate) prefix: String,
    /// 保存・検索用の `SHA-256`（小文字 hex）。
    pub(crate) hash: String,
}

/// 平文キーの `SHA-256` を小文字 hex で返す。
#[must_use]
pub(crate) fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// `choai_` で始まるランダムな API キーを生成する。
///
/// # Errors
///
/// 乱数を取得できないとき。
pub(crate) fn generate_api_key() -> Result<GeneratedApiKey, ApiError> {
    let mut bytes = [0u8; TOKEN_RANDOM_BYTES];
    getrandom::fill(&mut bytes).map_err(|_| ApiError::Internal)?;
    let mut plaintext = String::with_capacity(API_KEY_PREFIX.len() + TOKEN_RANDOM_BYTES * 2);
    plaintext.push_str(API_KEY_PREFIX);
    for byte in bytes {
        let _ = write!(plaintext, "{byte:02x}");
    }
    let prefix: String = plaintext.chars().take(PREFIX_VISIBLE_CHARS).collect();
    let hash = hash_token(&plaintext);
    Ok(GeneratedApiKey {
        plaintext,
        prefix,
        hash,
    })
}

fn bearer_token(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
}

pub(crate) async fn list_api_keys(
    State(state): State<ApiState>,
) -> Result<Json<Vec<ApiKeyDto>>, ApiError> {
    let keys = state
        .db
        .list_api_keys()?
        .into_iter()
        .map(ApiKeyDto::from)
        .collect();
    Ok(Json(keys))
}

pub(crate) async fn create_api_key(
    State(state): State<ApiState>,
    payload: Result<Json<CreateApiKey>, JsonRejection>,
) -> Result<(StatusCode, Json<CreatedApiKey>), ApiError> {
    let request = json_body(payload)?;
    let name = request.name.trim();
    if name.is_empty() {
        return Err(ApiError::BadRequest(
            "APIキーの名前を入力してください".to_owned(),
        ));
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::BadRequest(format!(
            "APIキーの名前は{MAX_NAME_CHARS}文字以内にしてください"
        )));
    }
    let generated = generate_api_key()?;
    let key = state
        .db
        .create_api_key(name, &generated.prefix, &generated.hash)?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedApiKey {
            api_key: key.into(),
            plaintext_key: generated.plaintext,
        }),
    ))
}

pub(crate) async fn delete_api_key(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
    headers: HeaderMap,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let key = state
        .db
        .get_api_key(id)?
        .ok_or_else(|| ApiError::NotFound(format!("APIキーが見つかりません: {id}")))?;
    if let Some(provided) = bearer_token(&headers)
        && hash_token(provided) == key.key_hash
    {
        return Err(ApiError::BadRequest(
            "使用中のAPIキーは失効できません".to_owned(),
        ));
    }
    state.db.revoke_api_key(id)?;
    Ok(StatusCode::NO_CONTENT)
}
