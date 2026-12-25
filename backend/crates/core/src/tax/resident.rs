//! 個人住民税・ふるさと納税の控除計算と限度額推定（令和7年分・令和8年分所得ベース）。
//!
//! - 基礎控除: 430,000 / 290,000 / 150,000 / 0 円（地方税法）
//! - 課税所得: 1,000 円未満切捨て
//! - 所得割: 標準税率 10%（道府県民税 4% + 市町村民税 6%）、調整控除後・控除後とも 100 円未満切捨て
//! - ふるさと納税控除: 所得税分（復興特別所得税 2.1% 含む）・住民税基本分 10%・特例分（所得割額の 20% 上限）
//! - 均等割: 標準 4,000 円 + 森林環境税 1,000 円（令和6年度以降）

use serde::{Deserialize, Serialize};

use crate::tax::{TaxError, ensure_non_negative};
use crate::{SourceRef, TaxYear, Yen, floor_to, mul_div_floor};

const CHECKED_DATE: &str = "2026-12-25";

const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。自治体独自の超過課税・減免等は反映されないため、最新の法令・自治体案内と照合してください。";

const SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "総務省「ふるさと納税のしくみ（税金の控除について）」",
        url: "https://www.soumu.go.jp/main_sosiki/jichi_zeisei/czaisei/czaisei_seido/furusato/mechanism/deduction.html",
        checked: CHECKED_DATE,
    },
    SourceRef {
        law: "総務省「森林環境税及び森林環境譲与税」",
        url: "https://www.soumu.go.jp/main_sosiki/jichi_zeisei/czaisei/czaisei_seido/150790_01.html",
        checked: CHECKED_DATE,
    },
    SourceRef {
        law: "地方税法（個人住民税・調整控除・寄附金税額控除）",
        url: "https://laws.e-gov.go.jp/law/325AC0000000226",
        checked: CHECKED_DATE,
    },
];

const PER_CAPITA_TAX_STANDARD: Yen = Yen::new(4_000);
const FOREST_ENVIRONMENT_TAX: Yen = Yen::new(1_000);
const FURUSATO_SELF_BURDEN: Yen = Yen::new(2_000);

/// 個人住民税・ふるさと納税計算の入力。金額はすべて年額・円・0 以上。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResidentTaxInput {
    /// 所得の対象年分（2025 / 2026 のみ対応）。
    pub tax_year: TaxYear,
    /// 合計所得金額。
    pub total_income: Yen,
    /// 基礎控除以外の住民税の所得控除合計。
    pub deductions_excluding_basic: Yen,
    /// 所得税との人的控除差の合計（基礎控除差 50,000 円を含む）。
    pub human_deduction_diff: Yen,
    /// 適用される所得税の限界税率（0 / 5 / 10 / 20 / 23 / 33 / 40 / 45）。
    pub income_tax_marginal_rate_percent: u8,
    /// ふるさと納税支払額。
    pub furusato_donation: Yen,
    /// 均等割・森林環境税を加算するか。
    pub include_per_capita_tax: bool,
}

/// ふるさと納税の控除内訳。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FurusatoDeductionBreakdown {
    /// 寄附金額。
    pub donation: Yen,
    /// 所得税からの控除額（復興特別所得税 2.1% 含む）。
    pub income_tax_deduction: Yen,
    /// 住民税基本分（10%）。
    pub resident_basic_credit: Yen,
    /// 住民税特例分（上限前）。
    pub resident_special_credit_raw: Yen,
    /// 住民税特例分の上限（所得割額 × 20%）。
    pub resident_special_credit_limit: Yen,
    /// 住民税特例分（上限後）。
    pub resident_special_credit: Yen,
    /// 控除合計。
    pub total_credit: Yen,
    /// 実質自己負担（`donation - total_credit`）。
    pub net_self_burden: Yen,
}

/// 個人住民税の計算結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResidentTaxResult {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 住民税の基礎控除。
    pub basic_deduction: Yen,
    /// 課税所得金額（1,000 円未満切捨て）。
    pub taxable_income: Yen,
    /// 調整控除前の所得割額。
    pub income_levy_before_credits: Yen,
    /// 調整控除。
    pub adjustment_credit: Yen,
    /// ふるさと納税控除前の所得割額（100 円未満切捨て）。
    pub income_levy_before_furusato: Yen,
    /// ふるさと納税の控除内訳。
    pub furusato: FurusatoDeductionBreakdown,
    /// ふるさと納税控除後の所得割額（100 円未満切捨て）。
    pub income_levy: Yen,
    /// 均等割（標準 4,000 円または 0）。
    pub per_capita_tax: Yen,
    /// 森林環境税（1,000 円または 0）。
    pub forest_environment_tax: Yen,
    /// 住民税・森林環境税の合計年額。
    pub total_tax: Yen,
    /// 根拠出典。
    pub sources: Vec<SourceRef>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

/// ふるさと納税の控除上限額（推定）の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FurusatoLimitResult {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 推定控除上限額（1,000 円未満切捨て、自己負担 2,000 円の目安）。
    pub estimated_limit: Yen,
    /// ふるさと納税控除前の所得割額（100 円未満切捨て）。
    pub income_levy_before_furusato: Yen,
    /// 住民税特例分の上限（所得割額 × 20%）。
    pub resident_special_credit_limit: Yen,
    /// 計算に使用した所得税の限界税率。
    pub income_tax_marginal_rate_percent: u8,
    /// 根拠出典。
    pub sources: Vec<SourceRef>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

fn ensure_supported_year(year: TaxYear) -> Result<(), TaxError> {
    match year.year() {
        2025 | 2026 => Ok(()),
        other => Err(TaxError::UnsupportedTaxYear(other)),
    }
}

fn validate_marginal_rate(rate: u8) -> Result<(), TaxError> {
    if matches!(rate, 0 | 5 | 10 | 20 | 23 | 33 | 40 | 45) {
        Ok(())
    } else {
        Err(TaxError::InvalidMarginalRate(rate))
    }
}

fn validate_input(input: &ResidentTaxInput) -> Result<(), TaxError> {
    ensure_supported_year(input.tax_year)?;
    validate_marginal_rate(input.income_tax_marginal_rate_percent)?;
    ensure_non_negative("total_income", input.total_income)?;
    ensure_non_negative(
        "deductions_excluding_basic",
        input.deductions_excluding_basic,
    )?;
    ensure_non_negative("human_deduction_diff", input.human_deduction_diff)?;
    ensure_non_negative("furusato_donation", input.furusato_donation)?;
    Ok(())
}

fn resident_basic_deduction(total_income: Yen) -> Yen {
    if total_income <= Yen::new(24_000_000) {
        Yen::new(430_000)
    } else if total_income <= Yen::new(24_500_000) {
        Yen::new(290_000)
    } else if total_income <= Yen::new(25_000_000) {
        Yen::new(150_000)
    } else {
        Yen::ZERO
    }
}

fn adjustment_credit(
    total_income: Yen,
    taxable_income: Yen,
    human_deduction_diff: Yen,
) -> Result<Yen, TaxError> {
    if taxable_income <= Yen::ZERO || total_income > Yen::new(25_000_000) {
        return Ok(Yen::ZERO);
    }
    if taxable_income <= Yen::new(2_000_000) {
        let base = human_deduction_diff.min(taxable_income);
        Ok(mul_div_floor(base, 5, 100)?)
    } else {
        let excess = taxable_income.checked_sub(Yen::new(2_000_000))?;
        let remaining = human_deduction_diff.checked_sub(excess)?.max(Yen::ZERO);
        let computed = mul_div_floor(remaining, 5, 100)?;
        Ok(computed.max(Yen::new(2_500)))
    }
}

fn base_levy_and_taxable(input: &ResidentTaxInput) -> Result<(Yen, Yen, Yen, Yen, Yen), TaxError> {
    let basic_deduction = resident_basic_deduction(input.total_income);
    let total_deductions = basic_deduction.checked_add(input.deductions_excluding_basic)?;
    let taxable_raw = input
        .total_income
        .checked_sub(total_deductions)?
        .max(Yen::ZERO);
    let taxable_income = floor_to(taxable_raw, 1_000)?;
    let income_levy_before_credits = mul_div_floor(taxable_income, 10, 100)?;
    let adj_credit = adjustment_credit(
        input.total_income,
        taxable_income,
        input.human_deduction_diff,
    )?;
    let levy_after_adj = income_levy_before_credits
        .checked_sub(adj_credit)?
        .max(Yen::ZERO);
    let income_levy_before_furusato = floor_to(levy_after_adj, 100)?;
    Ok((
        basic_deduction,
        taxable_income,
        income_levy_before_credits,
        adj_credit,
        income_levy_before_furusato,
    ))
}

fn furusato_assumptions(year: TaxYear) -> Vec<String> {
    vec![
        format!("対象年分: {} 年分所得", year.year()),
        "住民税標準税率 10%（道府県民税 4% + 市町村民税 6%）、自治体独自の超過課税・減免は対象外"
            .to_owned(),
        "均等割は令和6年度以降の標準額（4,000 円）+ 森林環境税（1,000 円）を使用".to_owned(),
        "ふるさと納税特例控除は個人住民税所得割額の 20% を上限とする（令和8年分までの規定）"
            .to_owned(),
    ]
}

/// 個人住民税およびふるさと納税の控除内訳を計算する。
///
/// # Errors
///
/// 未対応年分（2025 / 2026 以外）、負の入力、オーバーフロー。
pub fn calculate_resident_tax(input: &ResidentTaxInput) -> Result<ResidentTaxResult, TaxError> {
    validate_input(input)?;
    let (
        basic_deduction,
        taxable_income,
        income_levy_before_credits,
        adj_credit,
        income_levy_before_furusato,
    ) = base_levy_and_taxable(input)?;

    let special_limit = mul_div_floor(income_levy_before_furusato, 20, 100)?;
    let rate_with_recon_x1000 = i64::from(input.income_tax_marginal_rate_percent) * 1_021;

    let furusato_base = input
        .furusato_donation
        .checked_sub(FURUSATO_SELF_BURDEN)?
        .max(Yen::ZERO);
    let income_tax_deduction = if furusato_base > Yen::ZERO {
        mul_div_floor(furusato_base, rate_with_recon_x1000, 100_000)?
    } else {
        Yen::ZERO
    };

    let basic_cap = mul_div_floor(input.total_income, 30, 100)?;
    let basic_base = input
        .furusato_donation
        .min(basic_cap)
        .checked_sub(FURUSATO_SELF_BURDEN)?
        .max(Yen::ZERO);
    let resident_basic_credit = mul_div_floor(basic_base, 10, 100)?;

    let special_factor = (90_000 - rate_with_recon_x1000).max(0);
    let resident_special_credit_raw = if furusato_base > Yen::ZERO {
        mul_div_floor(furusato_base, special_factor, 100_000)?
    } else {
        Yen::ZERO
    };
    let resident_special_credit = resident_special_credit_raw.min(special_limit);

    let total_credit = income_tax_deduction
        .checked_add(resident_basic_credit)?
        .checked_add(resident_special_credit)?;
    let net_self_burden = input.furusato_donation.checked_sub(total_credit)?;

    let levy_after_furusato = income_levy_before_furusato
        .checked_sub(resident_basic_credit)?
        .checked_sub(resident_special_credit)?
        .max(Yen::ZERO);
    let income_levy = floor_to(levy_after_furusato, 100)?;

    let per_capita_tax = if input.include_per_capita_tax {
        PER_CAPITA_TAX_STANDARD
    } else {
        Yen::ZERO
    };
    let forest_environment_tax = if input.include_per_capita_tax {
        FOREST_ENVIRONMENT_TAX
    } else {
        Yen::ZERO
    };
    let total_tax = income_levy
        .checked_add(per_capita_tax)?
        .checked_add(forest_environment_tax)?;

    Ok(ResidentTaxResult {
        tax_year: input.tax_year,
        basic_deduction,
        taxable_income,
        income_levy_before_credits,
        adjustment_credit: adj_credit,
        income_levy_before_furusato,
        furusato: FurusatoDeductionBreakdown {
            donation: input.furusato_donation,
            income_tax_deduction,
            resident_basic_credit,
            resident_special_credit_raw,
            resident_special_credit_limit: special_limit,
            resident_special_credit,
            total_credit,
            net_self_burden,
        },
        income_levy,
        per_capita_tax,
        forest_environment_tax,
        total_tax,
        sources: SOURCES.to_vec(),
        assumptions: furusato_assumptions(input.tax_year),
        disclaimer: DISCLAIMER,
    })
}

/// 自己負担 2,000 円で収まるふるさと納税の推定上限額を計算する（1,000 円未満切捨て）。
///
/// # Errors
///
/// 未対応年分（2025 / 2026 以外）、負の入力、オーバーフロー。
pub fn estimate_furusato_limit(input: &ResidentTaxInput) -> Result<FurusatoLimitResult, TaxError> {
    validate_input(input)?;
    let (_, _, _, _, income_levy_before_furusato) = base_levy_and_taxable(input)?;
    let special_limit = mul_div_floor(income_levy_before_furusato, 20, 100)?;
    let rate_with_recon_x1000 = i64::from(input.income_tax_marginal_rate_percent) * 1_021;
    let denom = 90_000 - rate_with_recon_x1000;

    let estimated_limit = if special_limit <= Yen::ZERO || denom <= 0 {
        Yen::ZERO
    } else {
        let base_limit = mul_div_floor(special_limit, 100_000, denom)?;
        floor_to(base_limit.checked_add(FURUSATO_SELF_BURDEN)?, 1_000)?
    };

    Ok(FurusatoLimitResult {
        tax_year: input.tax_year,
        estimated_limit,
        income_levy_before_furusato,
        resident_special_credit_limit: special_limit,
        income_tax_marginal_rate_percent: input.income_tax_marginal_rate_percent,
        sources: SOURCES.to_vec(),
        assumptions: furusato_assumptions(input.tax_year),
        disclaimer: DISCLAIMER,
    })
}

#[cfg(test)]
mod tests;
