//! 為替レート API のハンドラ。

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use choai_core::{FxRate, convert_to_jpy};
use choai_store::InsertOutcome;
use choai_store::fx::{insert_rate, list_rates, lookup_rate};

use crate::ApiState;
use crate::error::ApiError;
use crate::fx_dto::{
    ConvertFxRequest, ConvertFxResultDto, FxImportSummaryDto, FxLookupQuery,
    ImportFxRatesCsvRequest, NewFxRateDto, RateLookupDto,
};
use crate::handlers::{json_body, query_params};

/// 為替レートの一覧を返す。
pub(crate) async fn list_fx_rates(
    State(state): State<ApiState>,
) -> Result<Json<Vec<FxRate>>, ApiError> {
    let rates = state.db.with_conn(list_rates)?;
    Ok(Json(rates))
}

/// 為替レートを登録する（新規 201、同一内容 200、衝突 409）。
pub(crate) async fn create_fx_rate(
    State(state): State<ApiState>,
    payload: Result<Json<NewFxRateDto>, JsonRejection>,
) -> Result<(StatusCode, Json<FxRate>), ApiError> {
    let request = json_body(payload)?;
    let rate = FxRate::new(request.into_core()?)?;
    let outcome = state.db.with_conn(|conn| insert_rate(conn, &rate))?;
    match outcome {
        InsertOutcome::Inserted(_) => Ok((StatusCode::CREATED, Json(rate))),
        InsertOutcome::Unchanged => Ok((StatusCode::OK, Json(rate))),
        _ => Err(ApiError::Internal),
    }
}

/// 要求日以前で最も近い為替レートを返す。
pub(crate) async fn lookup_fx_rate(
    State(state): State<ApiState>,
    params: Result<Query<FxLookupQuery>, QueryRejection>,
) -> Result<Json<RateLookupDto>, ApiError> {
    let query = query_params(params)?;
    let request = query.into_core()?;
    let selection = state.db.with_conn(|conn| lookup_rate(conn, &request))?;
    Ok(Json(RateLookupDto::from_selection(&selection)))
}

/// 為替レートを参照して USD を円換算する。
pub(crate) async fn convert_fx(
    State(state): State<ApiState>,
    payload: Result<Json<ConvertFxRequest>, JsonRejection>,
) -> Result<Json<ConvertFxResultDto>, ApiError> {
    let request = json_body(payload)?;
    let core = request.into_core()?;
    let selection = state
        .db
        .with_conn(|conn| lookup_rate(conn, &core.request))?;
    let yen = convert_to_jpy(&selection.rate, core.amount, core.rounding)?;
    Ok(Json(ConvertFxResultDto {
        lookup: RateLookupDto::from_selection(&selection),
        yen: yen.as_i64(),
    }))
}

/// 正規化 CSV を為替レートとして一括取込する（全行成功か全ロールバック）。
pub(crate) async fn import_fx_rates_csv(
    State(state): State<ApiState>,
    payload: Result<Json<ImportFxRatesCsvRequest>, JsonRejection>,
) -> Result<Json<FxImportSummaryDto>, ApiError> {
    let (csv, meta) = json_body(payload)?.into_parts()?;
    let summary = state.db.import_fx_rates_csv(&csv, &meta)?;
    Ok(Json(summary.into()))
}
