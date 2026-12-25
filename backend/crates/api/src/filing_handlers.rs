//! 申告書欄マッピング API のハンドラ。

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use choai_core::filing::{FilingMappingInput, map_filing};
use choai_core::tax::{calculate_income_tax, calculate_income_tax_with_securities};

use crate::ApiState;
use crate::error::ApiError;
use crate::filing_dto::{FilingMappingDto, FilingMappingRequest};
use crate::handlers::json_body;
use crate::securities_handlers::calculate_securities_tax_from_db;
use crate::tax_dto::IncomeTaxCore;

/// 所得税と証券税を計算し、申告書の欄へマッピングする。
pub(crate) async fn mapping(
    State(state): State<ApiState>,
    payload: Result<Json<FilingMappingRequest>, JsonRejection>,
) -> Result<Json<FilingMappingDto>, ApiError> {
    let request = json_body(payload)?;
    let IncomeTaxCore {
        input,
        securities: summary,
        foreign_tax_credit,
        carryovers,
    } = request.income.into_core()?;
    let tax = match summary {
        Some(securities) => calculate_income_tax_with_securities(
            &input,
            &securities,
            &foreign_tax_credit,
            &carryovers,
        )?,
        None => calculate_income_tax(&input)?,
    };
    let securities = request
        .securities
        .as_ref()
        .map(|request| calculate_securities_tax_from_db(&state, request))
        .transpose()?;
    if let Some(securities) = &securities
        && securities.tax_year.year() != tax.tax_year.year()
    {
        return Err(ApiError::Validation {
            message: format!(
                "所得税の年分 {} と証券税計算の年分 {} が一致しません",
                tax.tax_year.year(),
                securities.tax_year.year()
            ),
            details: None,
        });
    }
    let mapping = map_filing(&FilingMappingInput {
        tax: &tax,
        securities: securities.as_ref(),
    })?;
    Ok(Json(mapping.into()))
}
