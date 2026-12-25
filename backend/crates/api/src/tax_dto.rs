//! 税計算 API のリクエスト・レスポンス DTO とドメイン型の変換。

use choai_core::tax::{
    BlueDeduction, CarryoverUsed, DeductionBreakdown, ForeignTaxCarryover, ForeignTaxCreditExtra,
    ForeignTaxCreditResult, GeneralDividendIncome, IncomeBreakdown, IncomeTaxInput,
    LifeInsurancePaid, LocalTaxResidence, MedicalExpenseInput, MedicalMethod, SecuritiesTaxSummary,
    TaxCalculationResult,
};
use choai_core::{SourceRef, TaxYear, Yen};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;

fn to_tax_year(year: i32, field: &str) -> Result<TaxYear, ApiError> {
    TaxYear::new(year).map_err(|err| ApiError::BadRequest(format!("{field} が不正です: {err}")))
}

/// 青色申告特別控除の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum BlueDeductionDto {
    /// 白色申告（控除なし）。
    #[default]
    None,
    /// 10 万円。
    TenMan,
    /// 55 万円。
    FiftyFiveMan,
    /// 65 万円。
    SixtyFiveMan,
}

impl From<BlueDeductionDto> for BlueDeduction {
    fn from(value: BlueDeductionDto) -> Self {
        match value {
            BlueDeductionDto::None => Self::None,
            BlueDeductionDto::TenMan => Self::TenMan,
            BlueDeductionDto::FiftyFiveMan => Self::FiftyFiveMan,
            BlueDeductionDto::SixtyFiveMan => Self::SixtyFiveMan,
        }
    }
}

/// 医療費控除の計算方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MedicalMethodDto {
    /// 通常の医療費控除とセルフメディケーション税制の大きい方。
    #[default]
    Auto,
    /// 通常の医療費控除。
    Normal,
    /// セルフメディケーション税制。
    SelfMedication,
}

impl From<MedicalMethodDto> for MedicalMethod {
    fn from(value: MedicalMethodDto) -> Self {
        match value {
            MedicalMethodDto::Auto => Self::Auto,
            MedicalMethodDto::Normal => Self::Normal,
            MedicalMethodDto::SelfMedication => Self::SelfMedication,
        }
    }
}

/// 住民税の区分（外国税額控除の地方税限度額の按分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LocalTaxResidenceDto {
    /// 指定都市以外の区域内に住所。
    #[default]
    NonDesignatedCity,
    /// 指定都市の区域内に住所。
    DesignatedCity,
    /// 申告年分の翌年 1 月 1 日に国内に住所がない。
    OverseasOnNextJanuaryFirst,
}

impl From<LocalTaxResidenceDto> for LocalTaxResidence {
    fn from(value: LocalTaxResidenceDto) -> Self {
        match value {
            LocalTaxResidenceDto::NonDesignatedCity => Self::NonDesignatedCity,
            LocalTaxResidenceDto::DesignatedCity => Self::DesignatedCity,
            LocalTaxResidenceDto::OverseasOnNextJanuaryFirst => Self::OverseasOnNextJanuaryFirst,
        }
    }
}

/// 生命保険料の年間支払額。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct LifeInsurancePaidDto {
    /// 新契約の一般生命保険料。
    #[serde(default)]
    pub general_new: i64,
    /// 旧契約の一般生命保険料。
    #[serde(default)]
    pub general_old: i64,
    /// 介護医療保険料（新契約）。
    #[serde(default)]
    pub medical_care: i64,
    /// 個人年金保険料（新契約）。
    #[serde(default)]
    pub pension_new: i64,
    /// 個人年金保険料（旧契約）。
    #[serde(default)]
    pub pension_old: i64,
}

impl From<LifeInsurancePaidDto> for LifeInsurancePaid {
    fn from(value: LifeInsurancePaidDto) -> Self {
        Self {
            general_new: Yen::new(value.general_new),
            general_old: Yen::new(value.general_old),
            medical_care: Yen::new(value.medical_care),
            pension_new: Yen::new(value.pension_new),
            pension_old: Yen::new(value.pension_old),
        }
    }
}

/// 医療費控除の入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct MedicalExpenseDto {
    /// 支払った医療費。
    #[serde(default)]
    pub expenses: i64,
    /// 保険金・高額療養費等で補てんされる金額。
    #[serde(default)]
    pub reimbursed: i64,
    /// セルフメディケーション対象の購入費。
    #[serde(default)]
    pub self_medication_expenses: i64,
    /// 健康診断・予防接種等の一定の取組をしているか。
    #[serde(default)]
    pub self_medication_eligible: bool,
    /// 計算方法。
    #[serde(default)]
    pub method: MedicalMethodDto,
}

impl From<MedicalExpenseDto> for MedicalExpenseInput {
    fn from(value: MedicalExpenseDto) -> Self {
        Self {
            expenses: Yen::new(value.expenses),
            reimbursed: Yen::new(value.reimbursed),
            self_medication_expenses: Yen::new(value.self_medication_expenses),
            self_medication_eligible: value.self_medication_eligible,
            method: value.method.into(),
        }
    }
}

/// 総合課税を選択した配当所得の内訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct GeneralDividendIncomeDto {
    /// 国内株式の剰余金配当等。
    #[serde(default)]
    pub domestic_stock: i64,
    /// 証券投資信託の収益の分配。
    #[serde(default)]
    pub fund_distribution: i64,
    /// 外国法人の配当等。
    #[serde(default)]
    pub foreign: i64,
}

impl From<GeneralDividendIncomeDto> for GeneralDividendIncome {
    fn from(value: GeneralDividendIncomeDto) -> Self {
        Self {
            domestic_stock: Yen::new(value.domestic_stock),
            fund_distribution: Yen::new(value.fund_distribution),
            foreign: Yen::new(value.foreign),
        }
    }
}

impl From<GeneralDividendIncome> for GeneralDividendIncomeDto {
    fn from(value: GeneralDividendIncome) -> Self {
        Self {
            domestic_stock: value.domestic_stock.as_i64(),
            fund_distribution: value.fund_distribution.as_i64(),
            foreign: value.foreign.as_i64(),
        }
    }
}

/// 証券の計算結果から作る所得税への接続サマリー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecuritiesTaxSummaryDto {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// RSU の給与算入額。
    #[serde(default)]
    pub rsu_salary_revenue: i64,
    /// 総合課税の配当所得の内訳。
    #[serde(default)]
    pub general_dividends: GeneralDividendIncomeDto,
    /// 申告分離課税の譲渡所得等（繰越控除前）。
    #[serde(default)]
    pub separate_listed_gain_before: i64,
    /// 申告分離課税の譲渡所得等（繰越控除後）。
    #[serde(default)]
    pub separate_listed_gain_after: i64,
    /// 申告分離課税の配当所得等（繰越控除前）。
    #[serde(default)]
    pub separate_dividend_before: i64,
    /// 申告分離課税の配当所得等（繰越控除後）。
    #[serde(default)]
    pub separate_dividend_after: i64,
    /// 申告分離課税の利子所得等（繰越控除前）。
    #[serde(default)]
    pub separate_interest_before: i64,
    /// 申告分離課税の利子所得等（繰越控除後）。
    #[serde(default)]
    pub separate_interest_after: i64,
    /// 申告対象の源泉徴収税額。
    #[serde(default)]
    pub reported_withholding_tax: i64,
    /// 申告対象の外国源泉税額（円換算）。
    #[serde(default)]
    pub foreign_tax_paid: i64,
    /// 証券記録から算定した国外所得金額。
    #[serde(default)]
    pub foreign_source_income: i64,
}

impl From<SecuritiesTaxSummary> for SecuritiesTaxSummaryDto {
    fn from(value: SecuritiesTaxSummary) -> Self {
        Self {
            tax_year: value.tax_year.year(),
            rsu_salary_revenue: value.rsu_salary_revenue.as_i64(),
            general_dividends: value.general_dividends.into(),
            separate_listed_gain_before: value.separate_listed_gain_before.as_i64(),
            separate_listed_gain_after: value.separate_listed_gain_after.as_i64(),
            separate_dividend_before: value.separate_dividend_before.as_i64(),
            separate_dividend_after: value.separate_dividend_after.as_i64(),
            separate_interest_before: value.separate_interest_before.as_i64(),
            separate_interest_after: value.separate_interest_after.as_i64(),
            reported_withholding_tax: value.reported_withholding_tax.as_i64(),
            foreign_tax_paid: value.foreign_tax_paid.as_i64(),
            foreign_source_income: value.foreign_source_income.as_i64(),
        }
    }
}

impl SecuritiesTaxSummaryDto {
    fn into_core(self) -> Result<SecuritiesTaxSummary, ApiError> {
        Ok(SecuritiesTaxSummary {
            tax_year: to_tax_year(self.tax_year, "securities.tax_year")?,
            rsu_salary_revenue: Yen::new(self.rsu_salary_revenue),
            general_dividends: self.general_dividends.into(),
            separate_listed_gain_before: Yen::new(self.separate_listed_gain_before),
            separate_listed_gain_after: Yen::new(self.separate_listed_gain_after),
            separate_dividend_before: Yen::new(self.separate_dividend_before),
            separate_dividend_after: Yen::new(self.separate_dividend_after),
            separate_interest_before: Yen::new(self.separate_interest_before),
            separate_interest_after: Yen::new(self.separate_interest_after),
            reported_withholding_tax: Yen::new(self.reported_withholding_tax),
            foreign_tax_paid: Yen::new(self.foreign_tax_paid),
            foreign_source_income: Yen::new(self.foreign_source_income),
        })
    }
}

/// 外国税額控除の追加入力（証券から自動算定できない部分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCreditExtraDto {
    /// RSU のうち国外源泉に係る給与所得。
    #[serde(default)]
    pub rsu_foreign_income: i64,
    /// RSU の外国源泉税のうち国外源泉部分。
    #[serde(default)]
    pub rsu_foreign_tax_paid: i64,
    /// 住民税の区分。
    #[serde(default)]
    pub local_tax_residence: LocalTaxResidenceDto,
}

impl From<ForeignTaxCreditExtraDto> for ForeignTaxCreditExtra {
    fn from(value: ForeignTaxCreditExtraDto) -> Self {
        Self {
            rsu_foreign_income: Yen::new(value.rsu_foreign_income),
            rsu_foreign_tax_paid: Yen::new(value.rsu_foreign_tax_paid),
            local_tax_residence: value.local_tax_residence.into(),
        }
    }
}

/// 前年以前 3 年内の外国税額控除の繰越残高。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCarryoverDto {
    /// 残高が生じた年分（1〜9999）。
    pub year: i32,
    /// 控除限度超過額。
    pub excess: i64,
    /// 所得税の控除余裕額。
    pub income_margin: i64,
    /// 道府県民税の控除余裕額。
    pub prefectural_margin: i64,
    /// 市町村民税の控除余裕額。
    pub municipal_margin: i64,
}

impl ForeignTaxCarryoverDto {
    pub(crate) fn into_core(self) -> Result<ForeignTaxCarryover, ApiError> {
        Ok(ForeignTaxCarryover {
            year: to_tax_year(self.year, "carryover.year")?,
            excess: Yen::new(self.excess),
            income_margin: Yen::new(self.income_margin),
            prefectural_margin: Yen::new(self.prefectural_margin),
            municipal_margin: Yen::new(self.municipal_margin),
        })
    }
}

impl From<ForeignTaxCarryover> for ForeignTaxCarryoverDto {
    fn from(value: ForeignTaxCarryover) -> Self {
        Self {
            year: value.year.year(),
            excess: value.excess.as_i64(),
            income_margin: value.income_margin.as_i64(),
            prefectural_margin: value.prefectural_margin.as_i64(),
            municipal_margin: value.municipal_margin.as_i64(),
        }
    }
}

/// 所得税計算のリクエスト（`POST /v1/tax/income`）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IncomeTaxRequest {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// 給与収入。
    #[serde(default)]
    pub salary_revenue: i64,
    /// 所得金額調整控除の対象か。
    #[serde(default)]
    pub income_adjustment_eligible: bool,
    /// 事業収入。
    #[serde(default)]
    pub business_revenue: i64,
    /// 事業の必要経費。
    #[serde(default)]
    pub business_expenses: i64,
    /// 青色申告特別控除の区分。
    #[serde(default)]
    pub blue_deduction: BlueDeductionDto,
    /// その他の雑所得。
    #[serde(default)]
    pub misc_income: i64,
    /// 社会保険料控除の対象額。
    #[serde(default)]
    pub social_insurance: i64,
    /// 小規模企業共済等掛金控除の対象額。
    #[serde(default)]
    pub small_business_mutual_aid: i64,
    /// 生命保険料の支払額。
    #[serde(default)]
    pub life_insurance: LifeInsurancePaidDto,
    /// 23 歳未満の扶養親族がいるか。
    #[serde(default)]
    pub dependent_under_23: bool,
    /// 地震保険料の支払額。
    #[serde(default)]
    pub earthquake_insurance: i64,
    /// 旧長期損害保険料の支払額。
    #[serde(default)]
    pub old_long_term_insurance: i64,
    /// 医療費控除の入力。
    #[serde(default)]
    pub medical: MedicalExpenseDto,
    /// 寄附金控除の対象額。
    #[serde(default)]
    pub donations: i64,
    /// その他の所得控除。
    #[serde(default)]
    pub other_deductions: i64,
    /// 源泉徴収税額。
    #[serde(default)]
    pub withholding_tax: i64,
    /// 証券の計算結果から作る接続サマリー。
    #[serde(default)]
    pub securities: Option<SecuritiesTaxSummaryDto>,
    /// 外国税額控除の追加入力。`securities` 指定時のみ。
    #[serde(default)]
    pub foreign_tax_credit: Option<ForeignTaxCreditExtraDto>,
    /// 外国税額控除の繰越。`securities` 指定時のみ。
    #[serde(default)]
    pub foreign_tax_carryovers: Vec<ForeignTaxCarryoverDto>,
}

/// 所得税 API の内部表現（コア入力と証券接続・外税の部品）。
pub(crate) struct IncomeTaxCore {
    pub(crate) input: IncomeTaxInput,
    pub(crate) securities: Option<SecuritiesTaxSummary>,
    pub(crate) foreign_tax_credit: ForeignTaxCreditExtra,
    pub(crate) carryovers: Vec<ForeignTaxCarryover>,
}

impl IncomeTaxRequest {
    pub(crate) fn into_core(self) -> Result<IncomeTaxCore, ApiError> {
        if self.securities.is_none()
            && (self.foreign_tax_credit.is_some() || !self.foreign_tax_carryovers.is_empty())
        {
            return Err(ApiError::Validation {
                message:
                    "securities を指定しない場合は外国税額控除の追加入力・繰越を指定できません"
                        .to_owned(),
                details: None,
            });
        }
        let tax_year = to_tax_year(self.tax_year, "tax_year")?;
        let securities = self
            .securities
            .map(SecuritiesTaxSummaryDto::into_core)
            .transpose()?;
        let foreign_tax_credit = self
            .foreign_tax_credit
            .map(ForeignTaxCreditExtra::from)
            .unwrap_or_default();
        let carryovers = self
            .foreign_tax_carryovers
            .into_iter()
            .map(ForeignTaxCarryoverDto::into_core)
            .collect::<Result<Vec<_>, _>>()?;
        let input = IncomeTaxInput {
            tax_year,
            salary_revenue: Yen::new(self.salary_revenue),
            income_adjustment_eligible: self.income_adjustment_eligible,
            business_revenue: Yen::new(self.business_revenue),
            business_expenses: Yen::new(self.business_expenses),
            blue_deduction: self.blue_deduction.into(),
            misc_income: Yen::new(self.misc_income),
            social_insurance: Yen::new(self.social_insurance),
            small_business_mutual_aid: Yen::new(self.small_business_mutual_aid),
            life_insurance: self.life_insurance.into(),
            dependent_under_23: self.dependent_under_23,
            earthquake_insurance: Yen::new(self.earthquake_insurance),
            old_long_term_insurance: Yen::new(self.old_long_term_insurance),
            medical: self.medical.into(),
            donations: Yen::new(self.donations),
            other_deductions: Yen::new(self.other_deductions),
            withholding_tax: Yen::new(self.withholding_tax),
        };
        Ok(IncomeTaxCore {
            input,
            securities,
            foreign_tax_credit,
            carryovers,
        })
    }
}

/// 外国税額控除のリクエスト（`POST /v1/tax/foreign-credit`）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCreditRequest {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// その年分の所得税の額（外国税額控除前）。
    #[serde(default)]
    pub income_tax_before_credit: i64,
    /// その年分の復興特別所得税の額。
    #[serde(default)]
    pub reconstruction_tax_before_credit: i64,
    /// その年分の所得総額。
    #[serde(default)]
    pub total_income_amount: i64,
    /// その年分の国外所得金額。
    #[serde(default)]
    pub foreign_income: i64,
    /// その年分の控除対象外国所得税額。
    #[serde(default)]
    pub foreign_tax_paid: i64,
    /// 住民税の区分。
    #[serde(default)]
    pub local_tax_residence: LocalTaxResidenceDto,
    /// 前年以前 3 年内の繰越残高。
    #[serde(default)]
    pub carryovers: Vec<ForeignTaxCarryoverDto>,
}

/// 外国税額控除 API の内部表現（コア入力の部品）。
pub(crate) struct ForeignTaxCreditCore {
    pub(crate) tax_year: TaxYear,
    pub(crate) income_tax_before_credit: Yen,
    pub(crate) reconstruction_tax_before_credit: Yen,
    pub(crate) total_income_amount: Yen,
    pub(crate) foreign_income: Yen,
    pub(crate) foreign_tax_paid: Yen,
    pub(crate) local_tax_residence: LocalTaxResidence,
    pub(crate) carryovers: Vec<ForeignTaxCarryover>,
}

impl ForeignTaxCreditRequest {
    pub(crate) fn into_core(self) -> Result<ForeignTaxCreditCore, ApiError> {
        Ok(ForeignTaxCreditCore {
            tax_year: to_tax_year(self.tax_year, "tax_year")?,
            income_tax_before_credit: Yen::new(self.income_tax_before_credit),
            reconstruction_tax_before_credit: Yen::new(self.reconstruction_tax_before_credit),
            total_income_amount: Yen::new(self.total_income_amount),
            foreign_income: Yen::new(self.foreign_income),
            foreign_tax_paid: Yen::new(self.foreign_tax_paid),
            local_tax_residence: self.local_tax_residence.into(),
            carryovers: self
                .carryovers
                .into_iter()
                .map(ForeignTaxCarryoverDto::into_core)
                .collect::<Result<Vec<_>, _>>()?,
        })
    }
}

/// 一次情報の出典。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceRefDto {
    /// 法令名・条文。
    pub law: String,
    /// 一次情報の URL。
    pub url: String,
    /// 確認日（`YYYY-MM-DD`）。
    pub checked: String,
}

impl From<&SourceRef> for SourceRefDto {
    fn from(value: &SourceRef) -> Self {
        Self {
            law: value.law.to_owned(),
            url: value.url.to_owned(),
            checked: value.checked.to_owned(),
        }
    }
}

fn sources_to_dto(sources: &[SourceRef]) -> Vec<SourceRefDto> {
    sources.iter().map(SourceRefDto::from).collect()
}

/// 繰越控除で実際に控除した年別・税目別の額。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CarryoverUsedDto {
    /// 充当元の年分。
    pub year: i32,
    /// 所得税から追加控除した額。
    pub income_tax: i64,
    /// 道府県民税から追加控除した額。
    pub prefectural_tax: i64,
    /// 市町村民税から追加控除した額。
    pub municipal_tax: i64,
}

impl From<CarryoverUsed> for CarryoverUsedDto {
    fn from(value: CarryoverUsed) -> Self {
        Self {
            year: value.year.year(),
            income_tax: value.income_tax.as_i64(),
            prefectural_tax: value.prefectural_tax.as_i64(),
            municipal_tax: value.municipal_tax.as_i64(),
        }
    }
}

/// 外国税額控除の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ForeignTaxCreditResultDto {
    /// 調整国外所得金額。
    pub adjusted_foreign_income: i64,
    /// 所得税の控除限度額。
    pub income_tax_limit: i64,
    /// 復興特別所得税の控除限度額。
    pub reconstruction_tax_limit: i64,
    /// 道府県民税の控除限度額。
    pub prefectural_tax_limit: i64,
    /// 市町村民税の控除限度額。
    pub municipal_tax_limit: i64,
    /// 地方税の控除限度額（道府県 + 市町村）。
    pub local_tax_limit: i64,
    /// 当年の外国税を所得税から控除した額。
    pub income_tax_credit: i64,
    /// 当年の外国税を復興特別所得税から控除した額。
    pub reconstruction_tax_credit: i64,
    /// 当年の外国税を道府県民税から控除した額。
    pub prefectural_tax_credit: i64,
    /// 当年の外国税を市町村民税から控除した額。
    pub municipal_tax_credit: i64,
    /// 繰越から所得税に追加控除した額。
    pub carried_income_tax_credit: i64,
    /// 繰越から道府県民税に追加控除した額。
    pub carried_prefectural_tax_credit: i64,
    /// 繰越から市町村民税に追加控除した額。
    pub carried_municipal_tax_credit: i64,
    /// 当年分の控除限度超過額。
    pub excess_current_year: i64,
    /// 当年分の所得税の控除余裕額。
    pub income_margin_current_year: i64,
    /// 当年分の道府県民税の控除余裕額。
    pub prefectural_margin_current_year: i64,
    /// 当年分の市町村民税の控除余裕額。
    pub municipal_margin_current_year: i64,
    /// 繰越控除で実際に控除した年別の額。
    pub carryover_used: Vec<CarryoverUsedDto>,
    /// 翌年へ引き継ぐ繰越残高。
    pub carryover_out: Vec<ForeignTaxCarryoverDto>,
    /// 前提。
    pub assumptions: Vec<String>,
    /// 出典。
    pub sources: Vec<SourceRefDto>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<ForeignTaxCreditResult> for ForeignTaxCreditResultDto {
    fn from(value: ForeignTaxCreditResult) -> Self {
        Self {
            adjusted_foreign_income: value.adjusted_foreign_income.as_i64(),
            income_tax_limit: value.income_tax_limit.as_i64(),
            reconstruction_tax_limit: value.reconstruction_tax_limit.as_i64(),
            prefectural_tax_limit: value.prefectural_tax_limit.as_i64(),
            municipal_tax_limit: value.municipal_tax_limit.as_i64(),
            local_tax_limit: value.local_tax_limit.as_i64(),
            income_tax_credit: value.income_tax_credit.as_i64(),
            reconstruction_tax_credit: value.reconstruction_tax_credit.as_i64(),
            prefectural_tax_credit: value.prefectural_tax_credit.as_i64(),
            municipal_tax_credit: value.municipal_tax_credit.as_i64(),
            carried_income_tax_credit: value.carried_income_tax_credit.as_i64(),
            carried_prefectural_tax_credit: value.carried_prefectural_tax_credit.as_i64(),
            carried_municipal_tax_credit: value.carried_municipal_tax_credit.as_i64(),
            excess_current_year: value.excess_current_year.as_i64(),
            income_margin_current_year: value.income_margin_current_year.as_i64(),
            prefectural_margin_current_year: value.prefectural_margin_current_year.as_i64(),
            municipal_margin_current_year: value.municipal_margin_current_year.as_i64(),
            carryover_used: value.carryover_used.into_iter().map(Into::into).collect(),
            carryover_out: value.carryover_out.into_iter().map(Into::into).collect(),
            assumptions: value.assumptions,
            sources: sources_to_dto(&value.sources),
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}

/// 所得の内訳。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IncomeBreakdownDto {
    /// 給与収入。
    pub salary_revenue: i64,
    /// 所得金額調整控除前の給与所得。
    pub salary_income_before_adjustment: i64,
    /// 所得金額調整控除。
    pub income_adjustment: i64,
    /// 所得金額調整控除後の給与所得。
    pub salary_income: i64,
    /// 事業収入。
    pub business_revenue: i64,
    /// 事業の必要経費。
    pub business_expenses: i64,
    /// 適用した青色申告特別控除。
    pub blue_deduction_applied: i64,
    /// 事業所得（損失は負値）。
    pub business_income: i64,
    /// その他の雑所得。
    pub misc_income: i64,
    /// 合計所得金額。
    pub total_income: i64,
}

impl From<IncomeBreakdown> for IncomeBreakdownDto {
    fn from(value: IncomeBreakdown) -> Self {
        Self {
            salary_revenue: value.salary_revenue.as_i64(),
            salary_income_before_adjustment: value.salary_income_before_adjustment.as_i64(),
            income_adjustment: value.income_adjustment.as_i64(),
            salary_income: value.salary_income.as_i64(),
            business_revenue: value.business_revenue.as_i64(),
            business_expenses: value.business_expenses.as_i64(),
            blue_deduction_applied: value.blue_deduction_applied.as_i64(),
            business_income: value.business_income.as_i64(),
            misc_income: value.misc_income.as_i64(),
            total_income: value.total_income.as_i64(),
        }
    }
}

/// 所得控除の内訳。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DeductionBreakdownDto {
    /// 基礎控除。
    pub basic: i64,
    /// 社会保険料控除。
    pub social_insurance: i64,
    /// 小規模企業共済等掛金控除。
    pub small_business_mutual_aid: i64,
    /// 生命保険料控除。
    pub life_insurance: i64,
    /// 地震保険料控除。
    pub earthquake: i64,
    /// 医療費控除。
    pub medical: i64,
    /// 寄附金控除。
    pub donation: i64,
    /// その他の所得控除。
    pub other: i64,
    /// 所得控除の合計。
    pub total: i64,
}

impl From<DeductionBreakdown> for DeductionBreakdownDto {
    fn from(value: DeductionBreakdown) -> Self {
        Self {
            basic: value.basic.as_i64(),
            social_insurance: value.social_insurance.as_i64(),
            small_business_mutual_aid: value.small_business_mutual_aid.as_i64(),
            life_insurance: value.life_insurance.as_i64(),
            earthquake: value.earthquake.as_i64(),
            medical: value.medical.as_i64(),
            donation: value.donation.as_i64(),
            other: value.other.as_i64(),
            total: value.total.as_i64(),
        }
    }
}

/// 所得税計算の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IncomeTaxResultDto {
    /// 対象年分。
    pub tax_year: i32,
    /// 年分の表示名。
    pub rules_label: String,
    /// 所得の内訳。
    pub income: IncomeBreakdownDto,
    /// 所得控除の内訳。
    pub deductions: DeductionBreakdownDto,
    /// 課税所得。
    pub taxable_income: i64,
    /// 適用した限界税率（百分率）。課税所得 0 なら 0。
    pub marginal_rate_percent: u8,
    /// 基準所得税額。
    pub base_income_tax: i64,
    /// 復興特別所得税額。
    pub reconstruction_tax: i64,
    /// 所得税及び復興特別所得税の額。
    pub total_tax: i64,
    /// 源泉徴収税額。
    pub withholding_tax: i64,
    /// 申告納税額（正 = 納付、負 = 還付）。
    pub filing_tax: i64,
    /// 総合課税の配当所得。
    pub general_dividends: GeneralDividendIncomeDto,
    /// 総合課税分の所得税。
    pub comprehensive_income_tax: i64,
    /// 分離課税分の所得税。
    pub separate_income_tax: i64,
    /// 配当控除。
    pub dividend_credit: i64,
    /// 申告分離課税の課税標準。
    pub separate_taxable_base: i64,
    /// 外国税額控除の結果。
    pub foreign_tax_credit: ForeignTaxCreditResultDto,
    /// 申告納税額の計算に使った源泉徴収税額の合計。
    pub total_withholding_tax: i64,
    /// 計算に使った出典。
    pub sources: Vec<SourceRefDto>,
    /// 適用した前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<TaxCalculationResult> for IncomeTaxResultDto {
    fn from(value: TaxCalculationResult) -> Self {
        Self {
            tax_year: value.tax_year.year(),
            rules_label: value.rules_label.to_owned(),
            income: value.income.into(),
            deductions: value.deductions.into(),
            taxable_income: value.taxable_income.as_i64(),
            marginal_rate_percent: value.marginal_rate_percent,
            base_income_tax: value.base_income_tax.as_i64(),
            reconstruction_tax: value.reconstruction_tax.as_i64(),
            total_tax: value.total_tax.as_i64(),
            withholding_tax: value.withholding_tax.as_i64(),
            filing_tax: value.filing_tax.as_i64(),
            general_dividends: value.general_dividends.into(),
            comprehensive_income_tax: value.comprehensive_income_tax.as_i64(),
            separate_income_tax: value.separate_income_tax.as_i64(),
            dividend_credit: value.dividend_credit.as_i64(),
            separate_taxable_base: value.separate_taxable_base.as_i64(),
            foreign_tax_credit: value.foreign_tax_credit.into(),
            total_withholding_tax: value.total_withholding_tax.as_i64(),
            sources: sources_to_dto(&value.sources),
            assumptions: value.assumptions,
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}
