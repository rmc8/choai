//! 消費税・住民税・ふるさと納税 API のリクエスト・レスポンス DTO。

use choai_core::tax::{
    ConsumptionMethod, ConsumptionTaxInput, ConsumptionTaxResult, FurusatoDeductionBreakdown,
    FurusatoLimitResult, HousingCategory, HousingLoanCreditInput, HousingLoanCreditResult,
    ResidentTaxInput, ResidentTaxResult, SimplifiedBusinessClass, SimplifiedSaleInput,
};
use choai_core::{TaxYear, Yen};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::tax_dto::SourceRefDto;

fn to_tax_year(year: i32) -> Result<TaxYear, ApiError> {
    TaxYear::new(year).map_err(|err| ApiError::BadRequest(format!("tax_year が不正です: {err}")))
}

/// 簡易課税の事業区分別売上（入力）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimplifiedSaleDto {
    /// 事業区分（`class1`..=`class6`）。
    pub class: SimplifiedBusinessClass,
    /// 標準税率 10% 対象の税込売上。
    #[serde(default)]
    pub standard_sales_tax_included: i64,
    /// 軽減税率 8% 対象の税込売上。
    #[serde(default)]
    pub reduced_sales_tax_included: i64,
}

impl From<SimplifiedSaleDto> for SimplifiedSaleInput {
    fn from(value: SimplifiedSaleDto) -> Self {
        Self {
            class: value.class,
            standard_sales_tax_included: Yen::new(value.standard_sales_tax_included),
            reduced_sales_tax_included: Yen::new(value.reduced_sales_tax_included),
        }
    }
}

/// `POST /v1/tax/consumption` のリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumptionTaxRequest {
    /// 対象年分（2025 / 2026）。
    pub tax_year: i32,
    /// 計算方式（`two_wari_special` / `simplified` / `standard`）。
    pub method: ConsumptionMethod,
    /// 標準税率 10% 対象の税込課税売上。
    #[serde(default)]
    pub standard_sales_tax_included: i64,
    /// 軽減税率 8% 対象の税込課税売上。
    #[serde(default)]
    pub reduced_sales_tax_included: i64,
    /// 標準税率 10% 対象の税込課税仕入。
    #[serde(default)]
    pub standard_purchases_tax_included: i64,
    /// 軽減税率 8% 対象の税込課税仕入。
    #[serde(default)]
    pub reduced_purchases_tax_included: i64,
    /// 簡易課税の事業区分別売上。
    #[serde(default)]
    pub simplified_sales: Vec<SimplifiedSaleDto>,
    /// 中間納付税額（国税分）。
    #[serde(default)]
    pub interim_national_tax: i64,
    /// 中間納付税額（地方消費税分）。
    #[serde(default)]
    pub interim_local_tax: i64,
}

impl ConsumptionTaxRequest {
    /// ドメインの入力型へ変換する。
    ///
    /// # Errors
    ///
    /// `tax_year` が `TaxYear` の範囲外のとき 400。
    pub fn into_core(self) -> Result<ConsumptionTaxInput, ApiError> {
        Ok(ConsumptionTaxInput {
            tax_year: to_tax_year(self.tax_year)?,
            method: self.method,
            standard_sales_tax_included: Yen::new(self.standard_sales_tax_included),
            reduced_sales_tax_included: Yen::new(self.reduced_sales_tax_included),
            standard_purchases_tax_included: Yen::new(self.standard_purchases_tax_included),
            reduced_purchases_tax_included: Yen::new(self.reduced_purchases_tax_included),
            simplified_sales: self.simplified_sales.into_iter().map(Into::into).collect(),
            interim_national_tax: Yen::new(self.interim_national_tax),
            interim_local_tax: Yen::new(self.interim_local_tax),
        })
    }
}

/// `POST /v1/tax/consumption` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConsumptionTaxResultDto {
    /// 対象年分。
    pub tax_year: i32,
    /// 適用した計算方式。
    pub method: ConsumptionMethod,
    /// 標準税率 10% の課税標準額。
    pub standard_taxable_base: i64,
    /// 軽減税率 8% の課税標準額。
    pub reduced_taxable_base: i64,
    /// 売上に係る国税消費税額。
    pub output_national_tax: i64,
    /// 控除対象仕入税額（国税分）。
    pub input_credit_national_tax: i64,
    /// 差引国税消費税額。
    pub national_tax_due: i64,
    /// 地方消費税額。
    pub local_tax_due: i64,
    /// 中間納付税額（国税分）。
    pub interim_national_tax: i64,
    /// 中間納付税額（地方消費税分）。
    pub interim_local_tax: i64,
    /// 中間納付差引後の納付/還付額（国税分）。
    pub filing_national_tax: i64,
    /// 中間納付差引後の納付/還付額（地方消費税分）。
    pub filing_local_tax: i64,
    /// 合計納付/還付額。
    pub total_filing_tax: i64,
    /// 根拠出典。
    pub sources: Vec<SourceRefDto>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<ConsumptionTaxResult> for ConsumptionTaxResultDto {
    fn from(value: ConsumptionTaxResult) -> Self {
        Self {
            tax_year: value.tax_year.year(),
            method: value.method,
            standard_taxable_base: value.standard_taxable_base.as_i64(),
            reduced_taxable_base: value.reduced_taxable_base.as_i64(),
            output_national_tax: value.output_national_tax.as_i64(),
            input_credit_national_tax: value.input_credit_national_tax.as_i64(),
            national_tax_due: value.national_tax_due.as_i64(),
            local_tax_due: value.local_tax_due.as_i64(),
            interim_national_tax: value.interim_national_tax.as_i64(),
            interim_local_tax: value.interim_local_tax.as_i64(),
            filing_national_tax: value.filing_national_tax.as_i64(),
            filing_local_tax: value.filing_local_tax.as_i64(),
            total_filing_tax: value.total_filing_tax.as_i64(),
            sources: value.sources.iter().map(SourceRefDto::from).collect(),
            assumptions: value.assumptions,
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}

const fn default_true() -> bool {
    true
}

/// `POST /v1/tax/resident` および `POST /v1/tax/furusato-limit` のリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResidentTaxRequest {
    /// 所得の対象年分（2025 / 2026）。
    pub tax_year: i32,
    /// 合計所得金額。
    #[serde(default)]
    pub total_income: i64,
    /// 基礎控除以外の住民税の所得控除合計。
    #[serde(default)]
    pub deductions_excluding_basic: i64,
    /// 所得税との人的控除差の合計。
    #[serde(default)]
    pub human_deduction_diff: i64,
    /// 適用される所得税の限界税率（百分率）。
    #[serde(default)]
    pub income_tax_marginal_rate_percent: u8,
    /// ふるさと納税支払額。
    #[serde(default)]
    pub furusato_donation: i64,
    /// 均等割・森林環境税を加算するか（既定 `true`）。
    #[serde(default = "default_true")]
    pub include_per_capita_tax: bool,
}

impl ResidentTaxRequest {
    /// ドメインの入力型へ変換する。
    ///
    /// # Errors
    ///
    /// `tax_year` が `TaxYear` の範囲外のとき 400。
    pub fn into_core(self) -> Result<ResidentTaxInput, ApiError> {
        Ok(ResidentTaxInput {
            tax_year: to_tax_year(self.tax_year)?,
            total_income: Yen::new(self.total_income),
            deductions_excluding_basic: Yen::new(self.deductions_excluding_basic),
            human_deduction_diff: Yen::new(self.human_deduction_diff),
            income_tax_marginal_rate_percent: self.income_tax_marginal_rate_percent,
            furusato_donation: Yen::new(self.furusato_donation),
            include_per_capita_tax: self.include_per_capita_tax,
        })
    }
}

/// ふるさと納税の控除内訳（応答）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FurusatoDeductionBreakdownDto {
    /// 寄附金額。
    pub donation: i64,
    /// 所得税からの控除額。
    pub income_tax_deduction: i64,
    /// 住民税基本分。
    pub resident_basic_credit: i64,
    /// 住民税特例分（上限前）。
    pub resident_special_credit_raw: i64,
    /// 住民税特例分の上限。
    pub resident_special_credit_limit: i64,
    /// 住民税特例分（上限後）。
    pub resident_special_credit: i64,
    /// 控除合計。
    pub total_credit: i64,
    /// 実質自己負担。
    pub net_self_burden: i64,
}

impl From<FurusatoDeductionBreakdown> for FurusatoDeductionBreakdownDto {
    fn from(value: FurusatoDeductionBreakdown) -> Self {
        Self {
            donation: value.donation.as_i64(),
            income_tax_deduction: value.income_tax_deduction.as_i64(),
            resident_basic_credit: value.resident_basic_credit.as_i64(),
            resident_special_credit_raw: value.resident_special_credit_raw.as_i64(),
            resident_special_credit_limit: value.resident_special_credit_limit.as_i64(),
            resident_special_credit: value.resident_special_credit.as_i64(),
            total_credit: value.total_credit.as_i64(),
            net_self_burden: value.net_self_burden.as_i64(),
        }
    }
}

/// `POST /v1/tax/resident` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResidentTaxResultDto {
    /// 対象年分。
    pub tax_year: i32,
    /// 住民税の基礎控除。
    pub basic_deduction: i64,
    /// 課税所得金額。
    pub taxable_income: i64,
    /// 調整控除前の所得割額。
    pub income_levy_before_credits: i64,
    /// 調整控除。
    pub adjustment_credit: i64,
    /// ふるさと納税控除前の所得割額。
    pub income_levy_before_furusato: i64,
    /// ふるさと納税の控除内訳。
    pub furusato: FurusatoDeductionBreakdownDto,
    /// ふるさと納税控除後の所得割額。
    pub income_levy: i64,
    /// 均等割。
    pub per_capita_tax: i64,
    /// 森林環境税。
    pub forest_environment_tax: i64,
    /// 合計年額。
    pub total_tax: i64,
    /// 根拠出典。
    pub sources: Vec<SourceRefDto>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<ResidentTaxResult> for ResidentTaxResultDto {
    fn from(value: ResidentTaxResult) -> Self {
        Self {
            tax_year: value.tax_year.year(),
            basic_deduction: value.basic_deduction.as_i64(),
            taxable_income: value.taxable_income.as_i64(),
            income_levy_before_credits: value.income_levy_before_credits.as_i64(),
            adjustment_credit: value.adjustment_credit.as_i64(),
            income_levy_before_furusato: value.income_levy_before_furusato.as_i64(),
            furusato: value.furusato.into(),
            income_levy: value.income_levy.as_i64(),
            per_capita_tax: value.per_capita_tax.as_i64(),
            forest_environment_tax: value.forest_environment_tax.as_i64(),
            total_tax: value.total_tax.as_i64(),
            sources: value.sources.iter().map(SourceRefDto::from).collect(),
            assumptions: value.assumptions,
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}

/// `POST /v1/tax/furusato-limit` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FurusatoLimitResultDto {
    /// 対象年分。
    pub tax_year: i32,
    /// 推定控除上限額。
    pub estimated_limit: i64,
    /// ふるさと納税控除前の所得割額。
    pub income_levy_before_furusato: i64,
    /// 住民税特例分の上限。
    pub resident_special_credit_limit: i64,
    /// 計算に使用した所得税の限界税率。
    pub income_tax_marginal_rate_percent: u8,
    /// 根拠出典。
    pub sources: Vec<SourceRefDto>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<FurusatoLimitResult> for FurusatoLimitResultDto {
    fn from(value: FurusatoLimitResult) -> Self {
        Self {
            tax_year: value.tax_year.year(),
            estimated_limit: value.estimated_limit.as_i64(),
            income_levy_before_furusato: value.income_levy_before_furusato.as_i64(),
            resident_special_credit_limit: value.resident_special_credit_limit.as_i64(),
            income_tax_marginal_rate_percent: value.income_tax_marginal_rate_percent,
            sources: value.sources.iter().map(SourceRefDto::from).collect(),
            assumptions: value.assumptions,
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}

/// `POST /v1/tax/housing-loan-credit` のリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HousingLoanCreditRequest {
    /// 居住開始年（2025 / 2026）。
    pub residence_year: i32,
    /// 合計所得金額。
    #[serde(default)]
    pub total_income: i64,
    /// 年末の住宅ローン残高。
    #[serde(default)]
    pub year_end_loan_balance: i64,
    /// 住宅区分。
    pub category: HousingCategory,
    /// 子育て世帯・若者夫婦世帯の上乗せ対象か。
    #[serde(default)]
    pub child_rearing_or_young_couple: bool,
    /// 控除前の所得税額。
    #[serde(default)]
    pub income_tax_before_credit: i64,
    /// 住民税の課税総所得金額。
    #[serde(default)]
    pub resident_taxable_income: i64,
}

impl HousingLoanCreditRequest {
    /// ドメインの入力型へ変換する。
    ///
    /// # Errors
    ///
    /// `residence_year` が `TaxYear` の範囲外のとき 400。
    pub fn into_core(self) -> Result<HousingLoanCreditInput, ApiError> {
        let residence_year = TaxYear::new(self.residence_year)
            .map_err(|err| ApiError::BadRequest(format!("residence_year が不正です: {err}")))?;
        Ok(HousingLoanCreditInput {
            residence_year,
            total_income: Yen::new(self.total_income),
            year_end_loan_balance: Yen::new(self.year_end_loan_balance),
            category: self.category,
            child_rearing_or_young_couple: self.child_rearing_or_young_couple,
            income_tax_before_credit: Yen::new(self.income_tax_before_credit),
            resident_taxable_income: Yen::new(self.resident_taxable_income),
        })
    }
}

/// `POST /v1/tax/housing-loan-credit` の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HousingLoanCreditResultDto {
    /// 居住開始年。
    pub residence_year: i32,
    /// 所得要件・住宅区分を満たし控除対象か。
    pub eligible: bool,
    /// 適用される借入限度額。
    pub loan_limit: i64,
    /// 控除計算の対象となる年末残高。
    pub applicable_balance: i64,
    /// 税額上限前の控除額。
    pub credit_before_tax_cap: i64,
    /// 所得税から控除できる額。
    pub income_tax_credit: i64,
    /// 所得税から控除しきれない額。
    pub unused_credit: i64,
    /// 住民税からの控除可能額目安。
    pub estimated_resident_tax_credit: i64,
    /// 根拠出典。
    pub sources: Vec<SourceRefDto>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<HousingLoanCreditResult> for HousingLoanCreditResultDto {
    fn from(value: HousingLoanCreditResult) -> Self {
        Self {
            residence_year: value.residence_year.year(),
            eligible: value.eligible,
            loan_limit: value.loan_limit.as_i64(),
            applicable_balance: value.applicable_balance.as_i64(),
            credit_before_tax_cap: value.credit_before_tax_cap.as_i64(),
            income_tax_credit: value.income_tax_credit.as_i64(),
            unused_credit: value.unused_credit.as_i64(),
            estimated_resident_tax_credit: value.estimated_resident_tax_credit.as_i64(),
            sources: value.sources.iter().map(SourceRefDto::from).collect(),
            assumptions: value.assumptions,
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}
