//! 固定資産台帳・減価償却 API のハンドラ。

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde::Deserialize;

use crate::ApiState;
use crate::assets_dto::{
    DepreciationEntryDto, DepreciationPostDto, DepreciationPostSummaryDto, FixedAssetDto,
    NewFixedAssetDto, PostDepreciationRequest,
};
use crate::dto::parse_year;
use crate::error::ApiError;
use crate::handlers::{FiscalYearQuery, json_body, path_param, positive_id, query_params};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScheduleQuery {
    through_year: i32,
}

/// 固定資産の一覧を返す（ID 昇順）。
pub(crate) async fn list_assets(
    State(state): State<ApiState>,
) -> Result<Json<Vec<FixedAssetDto>>, ApiError> {
    let assets = state
        .db
        .list_fixed_assets()?
        .into_iter()
        .map(FixedAssetDto::from)
        .collect();
    Ok(Json(assets))
}

/// 固定資産を登録する。
pub(crate) async fn create_asset(
    State(state): State<ApiState>,
    payload: Result<Json<NewFixedAssetDto>, JsonRejection>,
) -> Result<(StatusCode, Json<FixedAssetDto>), ApiError> {
    let request = json_body(payload)?;
    let input = request.into_core()?;
    let created = state.db.create_fixed_asset(&input)?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

/// 固定資産を 1 件取得する。
pub(crate) async fn get_asset(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<FixedAssetDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let asset = state
        .db
        .get_fixed_asset(id)?
        .ok_or_else(|| ApiError::NotFound(format!("固定資産が見つかりません: {id}")))?;
    Ok(Json(asset.into()))
}

/// 固定資産を更新する（全項目置換。記帳済みなら 409）。
pub(crate) async fn update_asset(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
    payload: Result<Json<NewFixedAssetDto>, JsonRejection>,
) -> Result<Json<FixedAssetDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let request = json_body(payload)?;
    let input = request.into_core()?;
    let updated = state.db.update_fixed_asset(id, &input)?;
    Ok(Json(updated.into()))
}

/// 固定資産を削除する（償却エントリがあるなら 409）。
pub(crate) async fn delete_asset(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state.db.delete_fixed_asset(id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// 固定資産の償却スケジュールを返す。
pub(crate) async fn asset_schedule(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
    params: Result<Query<ScheduleQuery>, QueryRejection>,
) -> Result<Json<Vec<DepreciationEntryDto>>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let query = query_params(params)?;
    let through_year = parse_year(query.through_year)?;
    let entries = state
        .db
        .depreciation_schedule(id, through_year)?
        .into_iter()
        .map(DepreciationEntryDto::from)
        .collect();
    Ok(Json(entries))
}

/// 指定年度の記帳済み償却費一覧を返す。
pub(crate) async fn list_depreciation_posts(
    State(state): State<ApiState>,
    params: Result<Query<FiscalYearQuery>, QueryRejection>,
) -> Result<Json<Vec<DepreciationPostDto>>, ApiError> {
    let query = query_params(params)?;
    let year = parse_year(query.fiscal_year)?;
    let posts = state
        .db
        .list_depreciation_posts(year)?
        .into_iter()
        .map(DepreciationPostDto::from)
        .collect();
    Ok(Json(posts))
}

/// 指定年度の未記帳の償却費を資産ごとに仕訳化する。
pub(crate) async fn post_depreciation(
    State(state): State<ApiState>,
    payload: Result<Json<PostDepreciationRequest>, JsonRejection>,
) -> Result<Json<DepreciationPostSummaryDto>, ApiError> {
    let request = json_body(payload)?;
    let year = parse_year(request.fiscal_year)?;
    let summary = state.db.post_depreciation(year)?;
    Ok(Json(summary.into()))
}
