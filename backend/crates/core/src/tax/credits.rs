//! 住宅借入金等特別控除（住宅ローン控除）の計算（令和7年・令和8年居住分）。
//!
//! 新築・買取再販住宅の 4 区分と子育て・若者夫婦世帯の上乗せ限度額を扱う。
//! - 所得要件: 合計所得金額 2,000 万円以下
//! - 控除率: 0.7%（100 円未満切捨て）
//! - 控除しきれない額は住民税からの控除目安（課税所得 × 5%、上限 97,500 円）も返す

use serde::{Deserialize, Serialize};

use crate::tax::{TaxError, ensure_non_negative};
use crate::{SourceRef, TaxYear, Yen, floor_to, mul_div_floor};

const CHECKED_DATE: &str = "2026-12-25";

const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。床面積要件・建築確認日の経過措置等は対象外のため、最新の法令・国税庁案内と照合してください。";

const SOURCES: &[SourceRef] = &[SourceRef {
    law: "国税庁 No.1211-1「住宅の新築等をし、令和4年以降に居住の用に供した場合（住宅借入金等特別控除）」",
    url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1211-1.htm",
    checked: CHECKED_DATE,
}];

const INCOME_LIMIT: Yen = Yen::new(20_000_000);
const RESIDENT_CREDIT_CAP: Yen = Yen::new(97_500);

/// 住宅の省エネ性能等の区分（新築・買取再販）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum HousingCategory {
    /// 長期優良住宅・低炭素住宅。
    LongTermQualityOrLowCarbon,
    /// ZEH 水準省エネ住宅。
    ZehLevel,
    /// 省エネ基準適合住宅。
    EnergySavingStandard,
    /// その他の住宅（省エネ基準を満たさない住宅）。
    Other,
}

/// 住宅借入金等特別控除の入力。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HousingLoanCreditInput {
    /// 居住開始年（2025 / 2026 のみ対応）。
    pub residence_year: TaxYear,
    /// 合計所得金額（2,000 万円以下が要件）。
    pub total_income: Yen,
    /// 年末の住宅ローン残高。
    pub year_end_loan_balance: Yen,
    /// 住宅区分。
    pub category: HousingCategory,
    /// 子育て世帯・若者夫婦世帯の上乗せ対象か。
    pub child_rearing_or_young_couple: bool,
    /// 控除前の所得税額（所得税側の上限）。
    pub income_tax_before_credit: Yen,
    /// 住民税の課税総所得金額（控除目安用）。
    pub resident_taxable_income: Yen,
}

/// 住宅借入金等特別控除の計算結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HousingLoanCreditResult {
    /// 居住開始年。
    pub residence_year: TaxYear,
    /// 所得要件・住宅区分を満たし控除対象か。
    pub eligible: bool,
    /// 適用される借入限度額。
    pub loan_limit: Yen,
    /// 控除計算の対象となる年末残高。
    pub applicable_balance: Yen,
    /// 税額上限前の控除額（0.7%、100 円未満切捨て）。
    pub credit_before_tax_cap: Yen,
    /// 所得税から控除できる額。
    pub income_tax_credit: Yen,
    /// 所得税から控除しきれない額。
    pub unused_credit: Yen,
    /// 住民税からの控除可能額目安（参考値）。
    pub estimated_resident_tax_credit: Yen,
    /// 根拠出典。
    pub sources: Vec<SourceRef>,
    /// 計算前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum HouseholdType {
    Standard,
    ChildRearingOrYoungCouple,
}

fn loan_limit_for(
    year: TaxYear,
    category: HousingCategory,
    household: HouseholdType,
) -> Result<Yen, TaxError> {
    let man = 10_000;
    let amount = match year.year() {
        2025 => match (category, household) {
            (
                HousingCategory::LongTermQualityOrLowCarbon,
                HouseholdType::ChildRearingOrYoungCouple,
            ) => 5_000 * man,
            (HousingCategory::LongTermQualityOrLowCarbon, HouseholdType::Standard)
            | (HousingCategory::ZehLevel, HouseholdType::ChildRearingOrYoungCouple) => 4_500 * man,
            (HousingCategory::ZehLevel, HouseholdType::Standard) => 3_500 * man,
            (HousingCategory::EnergySavingStandard, HouseholdType::ChildRearingOrYoungCouple) => {
                4_000 * man
            }
            (HousingCategory::EnergySavingStandard, HouseholdType::Standard) => 3_000 * man,
            (HousingCategory::Other, _) => 0,
        },
        2026 => match (category, household) {
            (
                HousingCategory::LongTermQualityOrLowCarbon,
                HouseholdType::ChildRearingOrYoungCouple,
            ) => 5_000 * man,
            (HousingCategory::LongTermQualityOrLowCarbon, HouseholdType::Standard)
            | (HousingCategory::ZehLevel, HouseholdType::ChildRearingOrYoungCouple) => 4_500 * man,
            (HousingCategory::ZehLevel, HouseholdType::Standard) => 3_500 * man,
            (HousingCategory::EnergySavingStandard, HouseholdType::ChildRearingOrYoungCouple) => {
                3_000 * man
            }
            (HousingCategory::EnergySavingStandard, HouseholdType::Standard) => 2_000 * man,
            (HousingCategory::Other, _) => 0,
        },
        other => return Err(TaxError::UnsupportedTaxYear(other)),
    };
    Ok(Yen::new(amount))
}

/// 住宅借入金等特別控除を計算する。
///
/// 控除率 0.7%、100 円未満切捨て。
///
/// # Errors
///
/// 未対応年分（2025 / 2026 以外）、負の入力、オーバーフロー。
pub fn calculate_housing_loan_credit(
    input: &HousingLoanCreditInput,
) -> Result<HousingLoanCreditResult, TaxError> {
    let household = if input.child_rearing_or_young_couple {
        HouseholdType::ChildRearingOrYoungCouple
    } else {
        HouseholdType::Standard
    };
    let loan_limit = loan_limit_for(input.residence_year, input.category, household)?;
    ensure_non_negative("total_income", input.total_income)?;
    ensure_non_negative("year_end_loan_balance", input.year_end_loan_balance)?;
    ensure_non_negative("income_tax_before_credit", input.income_tax_before_credit)?;
    ensure_non_negative("resident_taxable_income", input.resident_taxable_income)?;

    let eligible = input.total_income <= INCOME_LIMIT && loan_limit > Yen::ZERO;
    let applicable_balance = if eligible {
        input.year_end_loan_balance.min(loan_limit)
    } else {
        Yen::ZERO
    };
    let raw_credit = mul_div_floor(applicable_balance, 7, 1_000)?;
    let credit_before_tax_cap = floor_to(raw_credit, 100)?;
    let income_tax_credit = credit_before_tax_cap.min(input.income_tax_before_credit);
    let unused_credit = credit_before_tax_cap.checked_sub(income_tax_credit)?;
    let resident_cap =
        mul_div_floor(input.resident_taxable_income, 5, 100)?.min(RESIDENT_CREDIT_CAP);
    let estimated_resident_tax_credit = unused_credit.min(resident_cap);

    let mut assumptions = vec![
        format!(
            "居住開始年: {} 年（新築・買取再販）",
            input.residence_year.year()
        ),
        "控除率 0.7%、100 円未満切捨て。合計所得金額 2,000 万円以下が要件".to_owned(),
        "住民税控除目安は min(控除不足額, min(課税所得 × 5%, 97,500 円))".to_owned(),
    ];
    if !eligible {
        assumptions.push("所得要件超過または対象外住宅区分のため控除額 0 円".to_owned());
    }

    Ok(HousingLoanCreditResult {
        residence_year: input.residence_year,
        eligible,
        loan_limit,
        applicable_balance,
        credit_before_tax_cap,
        income_tax_credit,
        unused_credit,
        estimated_resident_tax_credit,
        sources: SOURCES.to_vec(),
        assumptions,
        disclaimer: DISCLAIMER,
    })
}

#[cfg(test)]
mod tests;
