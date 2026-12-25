//! HTTP ハンドラ（会計年度・勘定科目・仕訳・監査ログ・決算書）。

use axum::Json;
use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use base64::Engine as _;
use choai_core::{Account, CsvImportProfile, FiscalYearStatus, TaxYear};
use serde::Deserialize;

use crate::ApiState;
use crate::dto::{
    AccountDto, AuditLogDto, BalanceSheetDto, CreateAccount, CreateFiscalYear, CreateJournal,
    FiscalYearDto, GeneralLedgerDto, HealthDto, ImportApplyResultDto, ImportCsvRequest,
    ImportPreviewDto, ImportSourceDto, JournalBookDto, JournalDto, ProfitAndLossDto, ServerInfoDto,
    TrialBalanceDto, UpdateAccount, UpdateFiscalYear, UpdateJournal, parse_year, to_new_journal,
};
use crate::error::ApiError;

#[derive(Deserialize)]
pub(crate) struct FiscalYearQuery {
    pub(crate) fiscal_year: i32,
}

#[derive(Deserialize)]
pub(crate) struct GeneralLedgerQuery {
    fiscal_year: i32,
    account_code: String,
}

#[derive(Deserialize, Default)]
pub(crate) struct DeleteJournalQuery {
    #[serde(default)]
    reason: Option<String>,
}

pub(crate) fn json_body<T>(payload: Result<Json<T>, JsonRejection>) -> Result<T, ApiError> {
    payload.map(|Json(value)| value).map_err(|err| {
        if err.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError::PayloadTooLarge
        } else {
            ApiError::BadRequest(format!("リクエスト JSON が不正です: {}", err.body_text()))
        }
    })
}

pub(crate) fn query_params<T>(params: Result<Query<T>, QueryRejection>) -> Result<T, ApiError> {
    params.map(|Query(value)| value).map_err(|err| {
        ApiError::BadRequest(format!("クエリパラメータが不正です: {}", err.body_text()))
    })
}

pub(crate) fn path_param<T>(path: Result<Path<T>, PathRejection>) -> Result<T, ApiError> {
    path.map(|Path(value)| value).map_err(|err| {
        ApiError::BadRequest(format!("パスパラメータが不正です: {}", err.body_text()))
    })
}

pub(crate) fn positive_id(id: i64) -> Result<i64, ApiError> {
    if id <= 0 {
        Err(ApiError::BadRequest(format!("ID は正の整数です: {id}")))
    } else {
        Ok(id)
    }
}

fn year_query(params: &FiscalYearQuery) -> Result<TaxYear, ApiError> {
    parse_year(params.fiscal_year)
}

pub(crate) async fn healthz() -> Json<HealthDto> {
    Json(HealthDto { status: "ok" })
}

pub(crate) async fn server_info(State(state): State<ApiState>) -> Json<ServerInfoDto> {
    Json(ServerInfoDto {
        mcp_http: state.mcp_http,
    })
}

pub(crate) async fn list_fiscal_years(
    State(state): State<ApiState>,
) -> Result<Json<Vec<FiscalYearDto>>, ApiError> {
    let years = state
        .db
        .list_fiscal_years()?
        .into_iter()
        .map(FiscalYearDto::from)
        .collect();
    Ok(Json(years))
}

pub(crate) async fn create_fiscal_year(
    State(state): State<ApiState>,
    payload: Result<Json<CreateFiscalYear>, JsonRejection>,
) -> Result<(StatusCode, Json<FiscalYearDto>), ApiError> {
    let request = json_body(payload)?;
    let year = parse_year(request.year)?;
    let created = state.db.create_fiscal_year(year)?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

pub(crate) async fn get_fiscal_year(
    State(state): State<ApiState>,
    path: Result<Path<i32>, PathRejection>,
) -> Result<Json<FiscalYearDto>, ApiError> {
    let year = parse_year(path_param(path)?)?;
    let found = state
        .db
        .get_fiscal_year(year)?
        .ok_or_else(|| ApiError::NotFound(format!("会計年度が見つかりません: {}", year.year())))?;
    Ok(Json(found.into()))
}

pub(crate) async fn update_fiscal_year(
    State(state): State<ApiState>,
    path: Result<Path<i32>, PathRejection>,
    payload: Result<Json<UpdateFiscalYear>, JsonRejection>,
) -> Result<Json<FiscalYearDto>, ApiError> {
    let year = parse_year(path_param(path)?)?;
    let request = json_body(payload)?;
    let status: FiscalYearStatus = request.status.into();
    let updated = state.db.set_fiscal_year_status(year, status)?;
    Ok(Json(updated.into()))
}

pub(crate) async fn list_accounts(
    State(state): State<ApiState>,
) -> Result<Json<Vec<AccountDto>>, ApiError> {
    let accounts = state
        .db
        .list_accounts()?
        .into_iter()
        .map(AccountDto::from)
        .collect();
    Ok(Json(accounts))
}

pub(crate) async fn create_account(
    State(state): State<ApiState>,
    payload: Result<Json<CreateAccount>, JsonRejection>,
) -> Result<(StatusCode, Json<AccountDto>), ApiError> {
    let request = json_body(payload)?;
    let account = Account::new(request.code, request.name, request.category.into())?;
    state.db.insert_account(&account)?;
    Ok((StatusCode::CREATED, Json(account.into())))
}

pub(crate) async fn get_account(
    State(state): State<ApiState>,
    path: Result<Path<String>, PathRejection>,
) -> Result<Json<AccountDto>, ApiError> {
    let code = path_param(path)?;
    let found = state
        .db
        .get_account(&code)?
        .ok_or_else(|| ApiError::NotFound(format!("勘定科目が見つかりません: {code}")))?;
    Ok(Json(found.into()))
}

pub(crate) async fn update_account(
    State(state): State<ApiState>,
    path: Result<Path<String>, PathRejection>,
    payload: Result<Json<UpdateAccount>, JsonRejection>,
) -> Result<Json<AccountDto>, ApiError> {
    let code = path_param(path)?;
    let request = json_body(payload)?;
    let updated = state.db.update_account_name(&code, &request.name)?;
    Ok(Json(updated.into()))
}

pub(crate) async fn delete_account(
    State(state): State<ApiState>,
    path: Result<Path<String>, PathRejection>,
) -> Result<StatusCode, ApiError> {
    let code = path_param(path)?;
    state.db.delete_account(&code)?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn list_journals(
    State(state): State<ApiState>,
    params: Result<Query<FiscalYearQuery>, QueryRejection>,
) -> Result<Json<Vec<JournalDto>>, ApiError> {
    let query = query_params(params)?;
    let year = year_query(&query)?;
    let journals = state
        .db
        .list_journals(year)?
        .into_iter()
        .map(JournalDto::from)
        .collect();
    Ok(Json(journals))
}

pub(crate) async fn create_journal(
    State(state): State<ApiState>,
    payload: Result<Json<CreateJournal>, JsonRejection>,
) -> Result<(StatusCode, Json<JournalDto>), ApiError> {
    let request = json_body(payload)?;
    let input = to_new_journal(
        &request.date,
        request.description,
        request.counterparty,
        request.source,
        request.lines,
    )?;
    let created = state.db.create_journal(&input)?;
    Ok((StatusCode::CREATED, Json(created.into())))
}

pub(crate) async fn get_journal(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<JournalDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let found = state
        .db
        .get_journal(id)?
        .ok_or_else(|| ApiError::NotFound(format!("仕訳が見つかりません: {id}")))?;
    Ok(Json(found.into()))
}

pub(crate) async fn update_journal(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
    payload: Result<Json<UpdateJournal>, JsonRejection>,
) -> Result<Json<JournalDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let request = json_body(payload)?;
    let input = to_new_journal(
        &request.date,
        request.description,
        request.counterparty,
        request.source,
        request.lines,
    )?;
    let updated = state
        .db
        .update_journal(id, &input, request.reason.as_deref())?;
    Ok(Json(updated.into()))
}

pub(crate) async fn delete_journal(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
    params: Result<Query<DeleteJournalQuery>, QueryRejection>,
) -> Result<StatusCode, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let query = query_params(params)?;
    state.db.delete_journal(id, query.reason.as_deref())?;
    Ok(StatusCode::NO_CONTENT)
}

pub(crate) async fn journal_audit(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<Vec<AuditLogDto>>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    if state.db.get_journal(id)?.is_none() {
        return Err(ApiError::NotFound(format!("仕訳が見つかりません: {id}")));
    }
    let rows = state.db.journal_audit(id)?;
    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        entries.push(AuditLogDto::try_from(row).map_err(|_| ApiError::Internal)?);
    }
    Ok(Json(entries))
}

pub(crate) async fn trial_balance(
    State(state): State<ApiState>,
    params: Result<Query<FiscalYearQuery>, QueryRejection>,
) -> Result<Json<TrialBalanceDto>, ApiError> {
    let query = query_params(params)?;
    let year = year_query(&query)?;
    Ok(Json(state.db.trial_balance(year)?.into()))
}

pub(crate) async fn profit_and_loss(
    State(state): State<ApiState>,
    params: Result<Query<FiscalYearQuery>, QueryRejection>,
) -> Result<Json<ProfitAndLossDto>, ApiError> {
    let query = query_params(params)?;
    let year = year_query(&query)?;
    Ok(Json(state.db.profit_and_loss(year)?.into()))
}

pub(crate) async fn balance_sheet(
    State(state): State<ApiState>,
    params: Result<Query<FiscalYearQuery>, QueryRejection>,
) -> Result<Json<BalanceSheetDto>, ApiError> {
    let query = query_params(params)?;
    let year = year_query(&query)?;
    Ok(Json(state.db.balance_sheet(year)?.into()))
}

pub(crate) async fn general_ledger(
    State(state): State<ApiState>,
    params: Result<Query<GeneralLedgerQuery>, QueryRejection>,
) -> Result<Json<GeneralLedgerDto>, ApiError> {
    let query = query_params(params)?;
    let year = parse_year(query.fiscal_year)?;
    let ledger = state.db.general_ledger(year, &query.account_code)?;
    Ok(Json(ledger.into()))
}

pub(crate) async fn journal_book(
    State(state): State<ApiState>,
    params: Result<Query<FiscalYearQuery>, QueryRejection>,
) -> Result<Json<JournalBookDto>, ApiError> {
    let query = query_params(params)?;
    let year = year_query(&query)?;
    Ok(Json(state.db.journal_book(year)?.into()))
}

/// 404 フォールバック（封筒形式）。
pub(crate) async fn fallback() -> impl IntoResponse {
    ApiError::NotFound("ルートが見つかりません".to_owned())
}

struct DecodedImport {
    profile: CsvImportProfile,
    file_name: Option<String>,
    bytes: Vec<u8>,
}

fn decode_import(
    payload: Result<Json<ImportCsvRequest>, JsonRejection>,
) -> Result<DecodedImport, ApiError> {
    let request = json_body(payload)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(request.content_base64.as_bytes())
        .map_err(|err| ApiError::BadRequest(format!("content_base64 が不正です: {err}")))?;
    Ok(DecodedImport {
        profile: request.profile,
        file_name: request.file_name,
        bytes,
    })
}

pub(crate) async fn import_csv_preview(
    State(state): State<ApiState>,
    payload: Result<Json<ImportCsvRequest>, JsonRejection>,
) -> Result<Json<ImportPreviewDto>, ApiError> {
    let decoded = decode_import(payload)?;
    let preview = state.db.preview_csv_import(
        &decoded.profile,
        decoded.file_name.as_deref(),
        &decoded.bytes,
    )?;
    Ok(Json(preview.into()))
}

pub(crate) async fn import_csv_apply(
    State(state): State<ApiState>,
    payload: Result<Json<ImportCsvRequest>, JsonRejection>,
) -> Result<Json<ImportApplyResultDto>, ApiError> {
    let decoded = decode_import(payload)?;
    let result = state.db.apply_csv_import(
        &decoded.profile,
        decoded.file_name.as_deref(),
        &decoded.bytes,
    )?;
    Ok(Json(result.into()))
}

pub(crate) async fn list_import_sources(
    State(state): State<ApiState>,
) -> Result<Json<Vec<ImportSourceDto>>, ApiError> {
    let sources = state
        .db
        .list_import_sources()?
        .into_iter()
        .map(ImportSourceDto::from)
        .collect();
    Ok(Json(sources))
}

pub(crate) async fn get_import_source(
    State(state): State<ApiState>,
    path: Result<Path<i64>, PathRejection>,
) -> Result<Json<ImportSourceDto>, ApiError> {
    let id = positive_id(path_param(path)?)?;
    let found = state
        .db
        .get_import_source(id)?
        .ok_or_else(|| ApiError::NotFound(format!("取込履歴が見つかりません: {id}")))?;
    Ok(Json(found.into()))
}
