//! 税計算 API のハンドラ（`choai_core::tax` の純粋関数を呼ぶ）。

use axum::Json;
use axum::extract::rejection::JsonRejection;
use choai_core::tax::{
    ForeignTaxCreditInput, calculate_consumption_tax, calculate_foreign_tax_credit,
    calculate_housing_loan_credit, calculate_income_tax, calculate_income_tax_with_securities,
    calculate_resident_tax, estimate_furusato_limit,
};

use crate::error::ApiError;
use crate::handlers::json_body;
use crate::tax_dto::{
    ForeignTaxCreditRequest, ForeignTaxCreditResultDto, IncomeTaxRequest, IncomeTaxResultDto,
};
use crate::tax_extra_dto::{
    ConsumptionTaxRequest, ConsumptionTaxResultDto, FurusatoLimitResultDto,
    HousingLoanCreditRequest, HousingLoanCreditResultDto, ResidentTaxRequest, ResidentTaxResultDto,
};

/// 所得税・復興特別所得税・申告納税額を計算する。
pub(crate) async fn calculate_income(
    payload: Result<Json<IncomeTaxRequest>, JsonRejection>,
) -> Result<Json<IncomeTaxResultDto>, ApiError> {
    let core = json_body(payload)?.into_core()?;
    let result = match core.securities {
        Some(securities) => calculate_income_tax_with_securities(
            &core.input,
            &securities,
            &core.foreign_tax_credit,
            &core.carryovers,
        )?,
        None => calculate_income_tax(&core.input)?,
    };
    Ok(Json(result.into()))
}

/// 外国税額控除を計算する。
pub(crate) async fn calculate_foreign_credit(
    payload: Result<Json<ForeignTaxCreditRequest>, JsonRejection>,
) -> Result<Json<ForeignTaxCreditResultDto>, ApiError> {
    let core = json_body(payload)?.into_core()?;
    let input = ForeignTaxCreditInput {
        tax_year: core.tax_year,
        income_tax_before_credit: core.income_tax_before_credit,
        reconstruction_tax_before_credit: core.reconstruction_tax_before_credit,
        total_income_amount: core.total_income_amount,
        foreign_income: core.foreign_income,
        foreign_tax_paid: core.foreign_tax_paid,
        local_tax_residence: core.local_tax_residence,
        carryovers: &core.carryovers,
    };
    let result = calculate_foreign_tax_credit(&input)?;
    Ok(Json(result.into()))
}

/// 消費税・地方消費税を計算する。
pub(crate) async fn calculate_consumption(
    payload: Result<Json<ConsumptionTaxRequest>, JsonRejection>,
) -> Result<Json<ConsumptionTaxResultDto>, ApiError> {
    let input = json_body(payload)?.into_core()?;
    let result = calculate_consumption_tax(&input)?;
    Ok(Json(result.into()))
}

/// 個人住民税・ふるさと納税控除を計算する。
pub(crate) async fn calculate_resident(
    payload: Result<Json<ResidentTaxRequest>, JsonRejection>,
) -> Result<Json<ResidentTaxResultDto>, ApiError> {
    let input = json_body(payload)?.into_core()?;
    let result = calculate_resident_tax(&input)?;
    Ok(Json(result.into()))
}

/// ふるさと納税の控除上限額（推定）を返す。
pub(crate) async fn furusato_limit(
    payload: Result<Json<ResidentTaxRequest>, JsonRejection>,
) -> Result<Json<FurusatoLimitResultDto>, ApiError> {
    let input = json_body(payload)?.into_core()?;
    let result = estimate_furusato_limit(&input)?;
    Ok(Json(result.into()))
}

/// 住宅借入金等特別控除（住宅ローン控除）を計算する。
pub(crate) async fn housing_loan_credit(
    payload: Result<Json<HousingLoanCreditRequest>, JsonRejection>,
) -> Result<Json<HousingLoanCreditResultDto>, ApiError> {
    let input = json_body(payload)?.into_core()?;
    let result = calculate_housing_loan_credit(&input)?;
    Ok(Json(result.into()))
}
