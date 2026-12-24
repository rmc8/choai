use crate::{KernelError, Yen, mul_div_ceil, mul_div_floor};

use crate::tax::TaxError;
use crate::tax::ensure_non_negative;
use crate::tax::rules::{LifeInsuranceTier, TaxRules};
use crate::tax::types::{
    LifeInsurancePaid, LifeInsuranceSpecial, MedicalExpenseInput, MedicalMethod,
};

/// 医療費控除の通常控除の最低額（国税庁 No.1120）。
pub(crate) const MEDICAL_FLOOR: Yen = Yen::new(100_000);
/// 医療費控除の通常控除の上限（国税庁 No.1120）。
pub(crate) const MEDICAL_CAP: Yen = Yen::new(2_000_000);
/// セルフメディケーション税制の足切り額（国税庁 No.1129）。
pub(crate) const SELF_MEDICATION_FLOOR: Yen = Yen::new(12_000);
/// セルフメディケーション税制の上限（国税庁 No.1129）。
pub(crate) const SELF_MEDICATION_CAP: Yen = Yen::new(88_000);
/// 寄附金控除の足切り額（国税庁 No.1155）。
pub(crate) const DONATION_FLOOR: Yen = Yen::new(2_000);
/// 地震保険料控除の上限（国税庁 No.1145）。
pub(crate) const EARTHQUAKE_CAP: Yen = Yen::new(50_000);
/// 旧長期損害保険料控除の全額控除の上限（国税庁 No.1145）。
pub(crate) const OLD_LONG_TERM_FULL: Yen = Yen::new(10_000);
/// 旧長期損害保険料控除の段階の上限（国税庁 No.1145）。
pub(crate) const OLD_LONG_TERM_MID: Yen = Yen::new(20_000);
/// 旧長期損害保険料控除の加算額（国税庁 No.1145）。
pub(crate) const OLD_LONG_TERM_ADD: Yen = Yen::new(5_000);
/// 旧長期損害保険料控除の上限（国税庁 No.1145）。
pub(crate) const OLD_LONG_TERM_CAP: Yen = Yen::new(15_000);

impl TaxRules {
    /// 合計所得金額に対する基礎控除（国税庁 No.1199、令和8年度税制改正）。
    ///
    /// 合計所得金額が負の値のときは最初の段階の控除額を返す。
    #[must_use]
    pub fn basic_deduction(&self, total_income: Yen) -> Yen {
        for tier in self.basic_deduction_tiers {
            if tier.up_to.is_none_or(|limit| total_income <= limit) {
                return tier.value;
            }
        }
        Yen::ZERO
    }

    /// 生命保険料控除（所得税）を計算する（国税庁 No.1140）。
    ///
    /// 新契約は 1 円未満切上げ。一般・個人年金で新旧両方がある場合は
    /// `min(上限, 新契約の控除 + 旧契約の控除)` と旧契約だけの控除の大きい方を取る。
    /// 3 区分（一般・介護医療・個人年金）の合計は 120,000 円上限。
    ///
    /// 令和8年分で `special` が [`LifeInsuranceSpecial::DependentUnder23`] のとき、
    /// 新契約の一般生命保険料の表と一般の新旧合算上限（60,000 円）を子育て特例に
    /// 置き換える。旧契約だけを選ぶ場合は特例を適用しない。令和7年分には特例がない。
    ///
    /// # Errors
    ///
    /// - 支払額に負の値があるとき [`TaxError::NegativeAmount`]
    /// - 計算が `i64` の範囲を超えたとき [`TaxError::Kernel`]
    pub fn life_insurance_deduction(
        &self,
        paid: &LifeInsurancePaid,
        special: LifeInsuranceSpecial,
    ) -> Result<Yen, TaxError> {
        ensure_non_negative("life_insurance.general_new", paid.general_new)?;
        ensure_non_negative("life_insurance.general_old", paid.general_old)?;
        ensure_non_negative("life_insurance.medical_care", paid.medical_care)?;
        ensure_non_negative("life_insurance.pension_new", paid.pension_new)?;
        ensure_non_negative("life_insurance.pension_old", paid.pension_old)?;

        let childcare = match (special, self.childcare_special) {
            (LifeInsuranceSpecial::DependentUnder23, Some(rules)) => Some(rules),
            _ => None,
        };
        let (general_new_tiers, general_new_cap, general_combined_cap) = match childcare {
            Some(rules) => (rules.general_new, rules.general_new_cap, rules.combined_cap),
            None => (
                self.life_insurance.general_new,
                self.life_insurance.general_new_cap,
                self.life_insurance.combined_cap,
            ),
        };

        let general_new =
            life_insurance_tiered(paid.general_new, general_new_tiers, general_new_cap)?;
        let general_old = life_insurance_tiered(
            paid.general_old,
            self.life_insurance.general_old,
            self.life_insurance.general_old_cap,
        )?;
        let general = combine_new_and_old(general_new, general_old, general_combined_cap)?;

        let medical_care = life_insurance_tiered(
            paid.medical_care,
            self.life_insurance.medical_care,
            self.life_insurance.medical_care_cap,
        )?;

        let pension_new = life_insurance_tiered(
            paid.pension_new,
            self.life_insurance.pension_new,
            self.life_insurance.pension_new_cap,
        )?;
        let pension_old = life_insurance_tiered(
            paid.pension_old,
            self.life_insurance.pension_old,
            self.life_insurance.pension_old_cap,
        )?;
        let pension =
            combine_new_and_old(pension_new, pension_old, self.life_insurance.combined_cap)?;

        let total = general.checked_add(medical_care)?.checked_add(pension)?;
        Ok(total.min(self.life_insurance.total_cap))
    }
}

/// 生命保険料控除の 1 区分を段階表で計算する（1 円未満切上げ）。
fn life_insurance_tiered(
    paid: Yen,
    tiers: &[LifeInsuranceTier],
    cap: Yen,
) -> Result<Yen, KernelError> {
    for tier in tiers {
        if paid <= tier.up_to {
            let base = mul_div_ceil(paid, 1, tier.divisor)?;
            return Ok(base.checked_add(tier.add)?.min(cap));
        }
    }
    Ok(cap)
}

/// 新契約と旧契約の控除額を合算し、上限と旧契約だけの控除の大きい方を返す。
fn combine_new_and_old(
    new_deduction: Yen,
    old_deduction: Yen,
    combined_cap: Yen,
) -> Result<Yen, KernelError> {
    let combined = new_deduction.checked_add(old_deduction)?.min(combined_cap);
    Ok(combined.max(old_deduction))
}

/// 地震保険料控除（国税庁 No.1145）。
///
/// 地震保険料は 50,000 円上限。旧長期損害保険料は 10,000 円以下は全額、
/// 20,000 円以下は 1/2 + 5,000 円（1 円未満切上げ）、20,000 円超は 15,000 円。
/// 両方ある場合は合計し 50,000 円上限。
///
/// # Errors
///
/// 計算が `i64` の範囲を超えたとき [`KernelError::Overflow`]。
pub(crate) fn earthquake_deduction(
    earthquake_insurance: Yen,
    old_long_term_insurance: Yen,
) -> Result<Yen, KernelError> {
    let earthquake = earthquake_insurance.min(EARTHQUAKE_CAP);
    let old_long_term = if old_long_term_insurance <= OLD_LONG_TERM_FULL {
        old_long_term_insurance
    } else if old_long_term_insurance <= OLD_LONG_TERM_MID {
        mul_div_ceil(old_long_term_insurance, 1, 2)?.checked_add(OLD_LONG_TERM_ADD)?
    } else {
        OLD_LONG_TERM_CAP
    };
    Ok(earthquake.checked_add(old_long_term)?.min(EARTHQUAKE_CAP))
}

/// 医療費控除（国税庁 No.1120 / No.1129）。
///
/// 通常控除は `min(2,000,000, max(0, max(0, 支払額 − 補てん額) − min(100,000, 所得の 5%)))`。
/// セルフメディケーション税制は対象要件を満たすとき
/// `min(88,000, max(0, 対象購入費 − 12,000))`。`Auto` は大きい方を取る。
///
/// # Errors
///
/// 計算が `i64` の範囲を超えたとき [`KernelError::Overflow`]。
pub(crate) fn medical_deduction(
    total_income: Yen,
    input: &MedicalExpenseInput,
) -> Result<Yen, KernelError> {
    let normal = normal_medical_deduction(total_income, input)?;
    let self_medication = if input.self_medication_eligible {
        let excess = input
            .self_medication_expenses
            .checked_sub(SELF_MEDICATION_FLOOR)?
            .max(Yen::ZERO);
        excess.min(SELF_MEDICATION_CAP)
    } else {
        Yen::ZERO
    };
    let deduction = match input.method {
        MedicalMethod::Auto => normal.max(self_medication),
        MedicalMethod::Normal => normal,
        MedicalMethod::SelfMedication => self_medication,
    };
    Ok(deduction)
}

/// 通常の医療費控除。
fn normal_medical_deduction(
    total_income: Yen,
    input: &MedicalExpenseInput,
) -> Result<Yen, KernelError> {
    let net = input.expenses.checked_sub(input.reimbursed)?.max(Yen::ZERO);
    let five_percent = mul_div_floor(total_income, 5, 100)?.max(Yen::ZERO);
    let threshold = five_percent.min(MEDICAL_FLOOR);
    let amount = net.checked_sub(threshold)?.max(Yen::ZERO);
    Ok(amount.min(MEDICAL_CAP))
}

/// 寄附金控除（所得税、国税庁 No.1155）。
///
/// `min(max(0, 寄附金 − 2,000), 合計所得金額の 40%)`。住民税の寄附金税額控除は含めない。
///
/// # Errors
///
/// 計算が `i64` の範囲を超えたとき [`KernelError::Overflow`]。
pub(crate) fn donation_deduction(total_income: Yen, donations: Yen) -> Result<Yen, KernelError> {
    let excess = donations.checked_sub(DONATION_FLOOR)?.max(Yen::ZERO);
    let cap = mul_div_floor(total_income, 40, 100)?.max(Yen::ZERO);
    Ok(excess.min(cap))
}

#[cfg(test)]
mod tests;
