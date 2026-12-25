//! バックアップ・エクスポート API のハンドラ。

use std::path::Path;

use axum::Json;
use axum::body::Body;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Query, State};
use axum::http::{StatusCode, header};
use axum::response::Response;
use serde::{Deserialize, Serialize};

use crate::ApiState;
use crate::error::ApiError;
use crate::handlers::{json_body, query_params};

/// バックアップ作成のリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BackupRequest {
    /// バックアップ先の絶対パス（存在してはならない）。
    pub dest: String,
}

/// バックアップ作成の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct BackupCreatedDto {
    /// 作成したバックアップのパス。
    pub path: String,
}

/// CSV エクスポートのクエリ。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExportCsvQuery {
    /// テーブル名。
    pub table: String,
}

/// `VACUUM INTO` でバックアップを作る。
pub(crate) async fn create_backup(
    State(state): State<ApiState>,
    payload: Result<Json<BackupRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<BackupCreatedDto>), ApiError> {
    let request = json_body(payload)?;
    let dest = request.dest;
    if dest.trim().is_empty() || !Path::new(&dest).is_absolute() {
        return Err(ApiError::BadRequest(format!(
            "dest は空でない絶対パスにしてください: {dest}"
        )));
    }
    state.db.backup_to(Path::new(&dest))?;
    Ok((StatusCode::CREATED, Json(BackupCreatedDto { path: dest })))
}

/// 全テーブルの JSON エクスポートをそのまま返す。
pub(crate) async fn export_json(State(state): State<ApiState>) -> Result<Response, ApiError> {
    let text = state.db.export_json()?;
    raw_response("application/json; charset=utf-8", text)
}

/// 1 テーブルの CSV エクスポートをそのまま返す。
pub(crate) async fn export_csv(
    State(state): State<ApiState>,
    params: Result<Query<ExportCsvQuery>, QueryRejection>,
) -> Result<Response, ApiError> {
    let query = query_params(params)?;
    if query.table.trim().is_empty() {
        return Err(ApiError::BadRequest("table が空です".to_owned()));
    }
    let text = state.db.export_table_csv(&query.table)?;
    raw_response("text/csv; charset=utf-8", text)
}

fn raw_response(content_type: &'static str, text: String) -> Result<Response, ApiError> {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .body(Body::from(text))
        .map_err(|_| ApiError::Internal)
}
