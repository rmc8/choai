//! 証券 API のハンドラ（台帳 CRUD・繰越・証券税計算・検証）。

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use choai_core::securities::{
    CarryoverLoss, DividendTaxationMethod, ListedSecuritiesTaxInput, ListedSecuritiesTaxResult,
    RsuVest, SecuritiesAccount, SecuritiesInstrument, calculate_listed_securities_tax,
};
use choai_core::{TaxYear, VerificationReport, Yen};

use crate::ApiState;
use crate::error::ApiError;
use crate::handlers::{json_body, path_param, positive_id};
use crate::securities_dto::{
    CarryoverLossDto, ForeignTaxCarryoverBodyDto, LossCarryoverDto, NewRsuVestDto,
    NewSecuritiesAccountDto, NewSecuritiesIncomeDto, NewSecuritiesInstrumentDto,
    NewSecuritiesTransactionDto, RsuVestDto, SecuritiesIncomeDto, SecuritiesTaxRequest,
    SecuritiesTaxResultDto, SecuritiesTransactionDto, to_tax_year,
};
use crate::tax_dto::ForeignTaxCarryoverDto;

fn year_params(path: Result<Path<i32>, PathRejection>) -> Result<TaxYear, ApiError> {
    let year = path_param(path)?;
    to_tax_year(year, "year")
}

/// 証券口座の一覧。
pub(crate) async fn list_accounts(
    State(state): State<ApiState>,
) -> Result<Json<Vec<SecuritiesAccount>>, ApiError> {
    Ok(Json(state.db.list_securities_accounts()?))
}

/// 証券口座を作成する。
pub(crate) async fn create_account(
    State(state): State<ApiState>,
    payload: Result<Json<NewSecuritiesAccountDto>, JsonRejection>,
) -> Result<(StatusCode, Json<SecuritiesAccount>), ApiError> {
    let request = json_body(payload)?;
    let created = state.db.insert_securities_account(&request.into_core())?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// 証券口座を取得する。
pub(crate) async fn get_account(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<SecuritiesAccount>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state
        .db
        .get_securities_account(id)?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("証券口座が見つかりません: {id}")))
}

/// 証券口座を削除する。
pub(crate) async fn delete_account(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state.db.delete_securities_account(id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// 銘柄の一覧。
pub(crate) async fn list_instruments(
    State(state): State<ApiState>,
) -> Result<Json<Vec<SecuritiesInstrument>>, ApiError> {
    Ok(Json(state.db.list_securities_instruments()?))
}

/// 銘柄を作成する。
pub(crate) async fn create_instrument(
    State(state): State<ApiState>,
    payload: Result<Json<NewSecuritiesInstrumentDto>, JsonRejection>,
) -> Result<(StatusCode, Json<SecuritiesInstrument>), ApiError> {
    let request = json_body(payload)?;
    let created = state
        .db
        .insert_securities_instrument(&request.into_core())?;
    Ok((StatusCode::CREATED, Json(created)))
}

/// 銘柄を取得する。
pub(crate) async fn get_instrument(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<SecuritiesInstrument>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state
        .db
        .get_securities_instrument(id)?
        .map(Json)
        .ok_or_else(|| ApiError::NotFound(format!("銘柄が見つかりません: {id}")))
}

/// 銘柄を削除する。
pub(crate) async fn delete_instrument(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state.db.delete_securities_instrument(id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// 証券取引の一覧。
pub(crate) async fn list_transactions(
    State(state): State<ApiState>,
) -> Result<Json<Vec<SecuritiesTransactionDto>>, ApiError> {
    let items = state
        .db
        .list_securities_transactions()?
        .iter()
        .map(SecuritiesTransactionDto::from)
        .collect();
    Ok(Json(items))
}

/// 証券取引を作成する。
pub(crate) async fn create_transaction(
    State(state): State<ApiState>,
    payload: Result<Json<NewSecuritiesTransactionDto>, JsonRejection>,
) -> Result<(StatusCode, Json<SecuritiesTransactionDto>), ApiError> {
    let request = json_body(payload)?;
    let instrument = state
        .db
        .get_securities_instrument(request.instrument_id)?
        .ok_or_else(|| {
            ApiError::NotFound(format!("銘柄が見つかりません: {}", request.instrument_id))
        })?;
    let input = request.into_core(instrument.currency)?;
    let created = state.db.insert_securities_transaction(&input)?;
    Ok((StatusCode::CREATED, Json((&created).into())))
}

/// 証券取引を取得する。
pub(crate) async fn get_transaction(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<SecuritiesTransactionDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state
        .db
        .get_securities_transaction(id)?
        .map(|item| Json(SecuritiesTransactionDto::from(&item)))
        .ok_or_else(|| ApiError::NotFound(format!("証券取引が見つかりません: {id}")))
}

/// 証券取引を削除する。
pub(crate) async fn delete_transaction(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state.db.delete_securities_transaction(id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// 証券収益の一覧。
pub(crate) async fn list_income(
    State(state): State<ApiState>,
) -> Result<Json<Vec<SecuritiesIncomeDto>>, ApiError> {
    let items = state
        .db
        .list_securities_income()?
        .iter()
        .map(SecuritiesIncomeDto::from)
        .collect();
    Ok(Json(items))
}

/// 証券収益を作成する。
pub(crate) async fn create_income(
    State(state): State<ApiState>,
    payload: Result<Json<NewSecuritiesIncomeDto>, JsonRejection>,
) -> Result<(StatusCode, Json<SecuritiesIncomeDto>), ApiError> {
    let request = json_body(payload)?;
    let instrument = state
        .db
        .get_securities_instrument(request.instrument_id)?
        .ok_or_else(|| {
            ApiError::NotFound(format!("銘柄が見つかりません: {}", request.instrument_id))
        })?;
    let input = request.into_core(instrument.currency)?;
    let created = state.db.insert_securities_income(&input)?;
    Ok((StatusCode::CREATED, Json((&created).into())))
}

/// 証券収益を取得する。
pub(crate) async fn get_income(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<SecuritiesIncomeDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state
        .db
        .get_securities_income(id)?
        .map(|item| Json(SecuritiesIncomeDto::from(&item)))
        .ok_or_else(|| ApiError::NotFound(format!("証券収益が見つかりません: {id}")))
}

/// 証券収益を削除する。
pub(crate) async fn delete_income(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state.db.delete_securities_income(id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// RSU 受給の一覧。
pub(crate) async fn list_rsu_vests(
    State(state): State<ApiState>,
) -> Result<Json<Vec<RsuVestDto>>, ApiError> {
    let items = state
        .db
        .list_rsu_vests()?
        .iter()
        .map(RsuVestDto::from)
        .collect();
    Ok(Json(items))
}

/// RSU 受給を作成する。
pub(crate) async fn create_rsu_vest(
    State(state): State<ApiState>,
    payload: Result<Json<NewRsuVestDto>, JsonRejection>,
) -> Result<(StatusCode, Json<RsuVestDto>), ApiError> {
    let request = json_body(payload)?;
    let instrument = state
        .db
        .get_securities_instrument(request.instrument_id)?
        .ok_or_else(|| {
            ApiError::NotFound(format!("銘柄が見つかりません: {}", request.instrument_id))
        })?;
    let input = request.into_core(instrument.currency)?;
    let created: RsuVest = state.db.insert_rsu_vest(&input)?;
    Ok((StatusCode::CREATED, Json((&created).into())))
}

/// RSU 受給を取得する。
pub(crate) async fn get_rsu_vest(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<RsuVestDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state
        .db
        .get_rsu_vest(id)?
        .map(|item| Json(RsuVestDto::from(&item)))
        .ok_or_else(|| ApiError::NotFound(format!("RSU 受給が見つかりません: {id}")))
}

/// RSU 受給を削除する。
pub(crate) async fn delete_rsu_vest(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    state.db.delete_rsu_vest(id)?;
    Ok(StatusCode::NO_CONTENT)
}

/// 譲渡損失繰越の一覧。
pub(crate) async fn list_loss_carryovers(
    State(state): State<ApiState>,
) -> Result<Json<Vec<CarryoverLossDto>>, ApiError> {
    let items = state
        .db
        .list_securities_carryovers()?
        .iter()
        .map(CarryoverLossDto::from)
        .collect();
    Ok(Json(items))
}

/// 譲渡損失繰越を登録・更新する。
pub(crate) async fn put_loss_carryover(
    State(state): State<ApiState>,
    path: Result<Path<i32>, PathRejection>,
    payload: Result<Json<LossCarryoverDto>, JsonRejection>,
) -> Result<Json<CarryoverLossDto>, ApiError> {
    let year = year_params(path)?;
    let request = json_body(payload)?;
    let loss = CarryoverLoss {
        year,
        amount: Yen::new(request.amount),
    };
    let saved = state.db.upsert_securities_carryover(&loss)?;
    Ok(Json(CarryoverLossDto::from(&saved)))
}

/// 譲渡損失繰越を削除する。
pub(crate) async fn delete_loss_carryover(
    State(state): State<ApiState>,
    path: Result<Path<i32>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let year = year_params(path)?;
    state.db.delete_securities_carryover(year.year())?;
    Ok(StatusCode::NO_CONTENT)
}

/// 外国税額控除繰越の一覧。
pub(crate) async fn list_foreign_tax_carryovers(
    State(state): State<ApiState>,
) -> Result<Json<Vec<ForeignTaxCarryoverDto>>, ApiError> {
    let items = state
        .db
        .list_foreign_tax_carryovers()?
        .into_iter()
        .map(ForeignTaxCarryoverDto::from)
        .collect();
    Ok(Json(items))
}

/// 外国税額控除繰越を登録・更新する。
pub(crate) async fn put_foreign_tax_carryover(
    State(state): State<ApiState>,
    path: Result<Path<i32>, PathRejection>,
    payload: Result<Json<ForeignTaxCarryoverBodyDto>, JsonRejection>,
) -> Result<Json<ForeignTaxCarryoverDto>, ApiError> {
    let year = year_params(path)?;
    let request = json_body(payload)?;
    let saved = state
        .db
        .upsert_foreign_tax_carryover(&request.into_core(year))?;
    Ok(Json(ForeignTaxCarryoverDto::from(saved)))
}

/// 外国税額控除繰越を削除する。
pub(crate) async fn delete_foreign_tax_carryover(
    State(state): State<ApiState>,
    path: Result<Path<i32>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let year = year_params(path)?;
    state.db.delete_foreign_tax_carryover(year.year())?;
    Ok(StatusCode::NO_CONTENT)
}

/// DB の証券レコードから年分の証券税額を計算する（`/v1/tax/securities` と filing で共有）。
pub(crate) fn calculate_securities_tax_from_db(
    state: &ApiState,
    request: &SecuritiesTaxRequest,
) -> Result<ListedSecuritiesTaxResult, ApiError> {
    let tax_year = to_tax_year(request.tax_year, "tax_year")?;
    let accounts = state.db.list_securities_accounts()?;
    let instruments = state.db.list_securities_instruments()?;
    let transactions = state.db.list_securities_transactions()?;
    let rsu_vests = state.db.list_rsu_vests()?;
    let income = state.db.list_securities_income()?;
    let carryovers = state.db.list_securities_carryovers()?;
    let reporting = request.reporting_tuples();
    let dividend_taxation = request.dividend_taxation_entries();
    let dividend_method: DividendTaxationMethod = request.dividend_method;
    let input = ListedSecuritiesTaxInput {
        tax_year,
        accounts: &accounts,
        instruments: &instruments,
        transactions: &transactions,
        rsu_vests: &rsu_vests,
        income: &income,
        reporting: &reporting,
        dividend_taxation: &dividend_taxation,
        dividend_method,
        carryover_losses: &carryovers,
    };
    Ok(calculate_listed_securities_tax(&input)?)
}

/// 年分の証券税額を計算する（保存済みレコードから）。
pub(crate) async fn calculate_securities_tax(
    State(state): State<ApiState>,
    payload: Result<Json<SecuritiesTaxRequest>, JsonRejection>,
) -> Result<Json<SecuritiesTaxResultDto>, ApiError> {
    let request = json_body(payload)?;
    let result = calculate_securities_tax_from_db(&state, &request)?;
    Ok(Json(SecuritiesTaxResultDto::from_result(result)))
}

/// 帳簿・証券台帳・監査ログの整合を検査する。
pub(crate) async fn verify(
    State(state): State<ApiState>,
) -> Result<Json<VerificationReport>, ApiError> {
    Ok(Json(state.db.verify_ledger()?))
}
