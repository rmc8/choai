use crate::{Yen, floor_to, mul_div_floor};

use crate::tax::deductions::{donation_deduction, earthquake_deduction, medical_deduction};
use crate::tax::rules::TaxRules;
use crate::tax::types::{
    BlueDeduction, DeductionBreakdown, IncomeBreakdown, IncomeTaxInput, LifeInsuranceSpecial,
    MedicalMethod, TaxCalculationResult,
};
use crate::tax::{TaxError, ensure_non_negative};

/// 計算結果に付ける固定の免責文言。
pub(crate) const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。確定申告前に最新の法令・公表資料と照合してください。";

/// 所得税・復興特別所得税・申告納税額（または還付額）を計算する。
///
/// 令和7年分（2025）と令和8年分（2026）に対応する。課税所得は 1,000 円未満切捨て、
/// 合計税額は 100 円未満切捨て。申告納税額（正）は 100 円未満切捨て、還付額（負）は
/// そのまま返す。
///
/// # Errors
///
/// - 未対応年分は [`TaxError::UnsupportedTaxYear`]
/// - 入力に負の値があるとき [`TaxError::NegativeAmount`]
/// - 計算が `i64` の範囲を超えたとき [`TaxError::Kernel`]
pub fn calculate_income_tax(input: &IncomeTaxInput) -> Result<TaxCalculationResult, TaxError> {
    let rules = TaxRules::for_year(input.tax_year)?;
    validate_input(input)?;

    let income = compute_income(input, rules)?;
    let deductions = compute_deductions(input, rules, income.total_income)?;

    let taxable_base = income
        .total_income
        .checked_sub(deductions.total)?
        .max(Yen::ZERO);
    let taxable_income = floor_to(taxable_base, 1_000)?;

    let (marginal_rate_percent, base_income_tax) = if taxable_income == Yen::ZERO {
        (0_u8, Yen::ZERO)
    } else {
        let bracket = rules.bracket_for(taxable_income);
        let tax = mul_div_floor(taxable_income, i64::from(bracket.rate_percent), 100)?
            .checked_sub(bracket.deduction)?;
        (bracket.rate_percent, tax)
    };
    let reconstruction_tax = mul_div_floor(
        base_income_tax,
        rules.reconstruction_numerator,
        rules.reconstruction_denominator,
    )?;
    let total_tax = floor_to(base_income_tax.checked_add(reconstruction_tax)?, 100)?;
    let difference = total_tax.checked_sub(input.withholding_tax)?;
    let filing_tax = if difference > Yen::ZERO {
        floor_to(difference, 100)?
    } else {
        difference
    };

    let assumptions = assumptions(input, rules, income.income_adjustment);

    Ok(TaxCalculationResult {
        tax_year: rules.tax_year(),
        rules_label: rules.label(),
        income,
        deductions,
        taxable_income,
        marginal_rate_percent,
        base_income_tax,
        reconstruction_tax,
        total_tax,
        withholding_tax: input.withholding_tax,
        filing_tax,
        sources: rules.sources().to_vec(),
        assumptions,
        disclaimer: DISCLAIMER,
    })
}

/// 給与所得・事業所得・雑所得と合計所得金額を計算する。
fn compute_income(input: &IncomeTaxInput, rules: &TaxRules) -> Result<IncomeBreakdown, TaxError> {
    let salary_income_before_adjustment = rules.salary_income(input.salary_revenue)?;
    let income_adjustment = if input.income_adjustment_eligible {
        rules.income_adjustment(input.salary_revenue)?
    } else {
        Yen::ZERO
    };
    let salary_income = salary_income_before_adjustment
        .checked_sub(income_adjustment)?
        .max(Yen::ZERO);

    let business_before_blue = input
        .business_revenue
        .checked_sub(input.business_expenses)?;
    let blue_deduction_applied = if business_before_blue > Yen::ZERO {
        input.blue_deduction.amount().min(business_before_blue)
    } else {
        Yen::ZERO
    };
    let business_income = business_before_blue.checked_sub(blue_deduction_applied)?;

    let total_income = salary_income
        .checked_add(business_income)?
        .checked_add(input.misc_income)?
        .max(Yen::ZERO);

    Ok(IncomeBreakdown {
        salary_revenue: input.salary_revenue,
        salary_income_before_adjustment,
        income_adjustment,
        salary_income,
        business_revenue: input.business_revenue,
        business_expenses: input.business_expenses,
        blue_deduction_applied,
        business_income,
        misc_income: input.misc_income,
        total_income,
    })
}

/// 所得控除の内訳と合計を計算する。
fn compute_deductions(
    input: &IncomeTaxInput,
    rules: &TaxRules,
    total_income: Yen,
) -> Result<DeductionBreakdown, TaxError> {
    let basic = rules.basic_deduction(total_income);
    let life_insurance_special = if input.dependent_under_23 {
        LifeInsuranceSpecial::DependentUnder23
    } else {
        LifeInsuranceSpecial::None
    };
    let life_insurance =
        rules.life_insurance_deduction(&input.life_insurance, life_insurance_special)?;
    let earthquake =
        earthquake_deduction(input.earthquake_insurance, input.old_long_term_insurance)?;
    let medical = medical_deduction(total_income, &input.medical)?;
    let donation = donation_deduction(total_income, input.donations)?;
    let total = Yen::checked_sum([
        basic,
        input.social_insurance,
        input.small_business_mutual_aid,
        life_insurance,
        earthquake,
        medical,
        donation,
        input.other_deductions,
    ])?;

    Ok(DeductionBreakdown {
        basic,
        social_insurance: input.social_insurance,
        small_business_mutual_aid: input.small_business_mutual_aid,
        life_insurance,
        earthquake,
        medical,
        donation,
        other: input.other_deductions,
        total,
    })
}

/// 入力の金額がすべて 0 以上であることを確かめる。
fn validate_input(input: &IncomeTaxInput) -> Result<(), TaxError> {
    let fields = [
        ("salary_revenue", input.salary_revenue),
        ("business_revenue", input.business_revenue),
        ("business_expenses", input.business_expenses),
        ("misc_income", input.misc_income),
        ("social_insurance", input.social_insurance),
        ("small_business_mutual_aid", input.small_business_mutual_aid),
        (
            "life_insurance.general_new",
            input.life_insurance.general_new,
        ),
        (
            "life_insurance.general_old",
            input.life_insurance.general_old,
        ),
        (
            "life_insurance.medical_care",
            input.life_insurance.medical_care,
        ),
        (
            "life_insurance.pension_new",
            input.life_insurance.pension_new,
        ),
        (
            "life_insurance.pension_old",
            input.life_insurance.pension_old,
        ),
        ("earthquake_insurance", input.earthquake_insurance),
        ("old_long_term_insurance", input.old_long_term_insurance),
        ("medical.expenses", input.medical.expenses),
        ("medical.reimbursed", input.medical.reimbursed),
        (
            "medical.self_medication_expenses",
            input.medical.self_medication_expenses,
        ),
        ("donations", input.donations),
        ("other_deductions", input.other_deductions),
        ("withholding_tax", input.withholding_tax),
    ];
    for (field, value) in fields {
        ensure_non_negative(field, value)?;
    }
    Ok(())
}

/// 適用した前提の一覧を作る。順序は固定。
fn assumptions(input: &IncomeTaxInput, rules: &TaxRules, income_adjustment: Yen) -> Vec<String> {
    let mut assumptions = Vec::new();
    assumptions.push(format!("給与所得は{}の給与所得控除で計算", rules.label()));
    if income_adjustment > Yen::ZERO {
        assumptions.push("所得金額調整控除を適用".to_string());
    } else {
        assumptions.push("所得金額調整控除は適用しない".to_string());
    }
    if input.blue_deduction == BlueDeduction::None {
        assumptions.push("青色申告特別控除は適用しない".to_string());
    } else {
        assumptions.push("青色申告特別控除は入力された区分を事業所得の範囲内で適用".to_string());
    }
    if input.dependent_under_23 && rules.childcare_special.is_some() {
        assumptions.push("生命保険料控除は令和8年分の子育て特例を適用".to_string());
    } else {
        assumptions.push("生命保険料控除は通常の控除額で計算".to_string());
    }
    let medical_assumption = match input.medical.method {
        MedicalMethod::Auto => "医療費控除は通常とセルフメディケーションの大きい方を選択",
        MedicalMethod::Normal => "医療費控除は通常の医療費控除を適用",
        MedicalMethod::SelfMedication => "医療費控除はセルフメディケーション税制を適用",
    };
    assumptions.push(medical_assumption.to_string());
    assumptions.push("住宅ローン控除等の税額控除は含まない".to_string());
    assumptions.push("住民税・ふるさと納税の限度額・消費税は含まない".to_string());
    assumptions.push("配偶者・扶養控除等は other_deductions として入力".to_string());
    assumptions
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tax::types::{LifeInsurancePaid, MedicalExpenseInput};
    use crate::{KernelError, TaxYear};

    fn zero_life_insurance() -> LifeInsurancePaid {
        LifeInsurancePaid {
            general_new: Yen::ZERO,
            general_old: Yen::ZERO,
            medical_care: Yen::ZERO,
            pension_new: Yen::ZERO,
            pension_old: Yen::ZERO,
        }
    }

    fn minimal_input(year: i32) -> IncomeTaxInput {
        IncomeTaxInput {
            tax_year: TaxYear::new(year).unwrap(),
            salary_revenue: Yen::ZERO,
            income_adjustment_eligible: false,
            business_revenue: Yen::ZERO,
            business_expenses: Yen::ZERO,
            blue_deduction: BlueDeduction::None,
            misc_income: Yen::ZERO,
            social_insurance: Yen::ZERO,
            small_business_mutual_aid: Yen::ZERO,
            life_insurance: zero_life_insurance(),
            dependent_under_23: false,
            earthquake_insurance: Yen::ZERO,
            old_long_term_insurance: Yen::ZERO,
            medical: MedicalExpenseInput::zero(),
            donations: Yen::ZERO,
            other_deductions: Yen::ZERO,
            withholding_tax: Yen::ZERO,
        }
    }

    fn golden_input(year: i32) -> IncomeTaxInput {
        IncomeTaxInput {
            tax_year: TaxYear::new(year).unwrap(),
            salary_revenue: Yen::ZERO,
            income_adjustment_eligible: false,
            business_revenue: Yen::new(8_000_000),
            business_expenses: Yen::new(3_000_000),
            blue_deduction: BlueDeduction::SixtyFiveMan,
            misc_income: Yen::ZERO,
            social_insurance: Yen::new(600_000),
            small_business_mutual_aid: Yen::new(240_000),
            life_insurance: LifeInsurancePaid {
                general_new: Yen::new(100_000),
                ..zero_life_insurance()
            },
            dependent_under_23: false,
            earthquake_insurance: Yen::new(20_000),
            old_long_term_insurance: Yen::ZERO,
            medical: MedicalExpenseInput {
                expenses: Yen::new(300_000),
                reimbursed: Yen::new(50_000),
                self_medication_expenses: Yen::ZERO,
                self_medication_eligible: false,
                method: MedicalMethod::Auto,
            },
            donations: Yen::new(50_000),
            other_deductions: Yen::ZERO,
            withholding_tax: Yen::ZERO,
        }
    }

    #[test]
    fn golden_reiwa7() {
        let result = calculate_income_tax(&golden_input(2025)).unwrap();
        assert_eq!(result.rules_label, "令和7年分");
        assert_eq!(result.income.business_income, Yen::new(4_350_000));
        assert_eq!(result.income.total_income, Yen::new(4_350_000));
        assert_eq!(result.deductions.basic, Yen::new(680_000));
        assert_eq!(result.deductions.total, Yen::new(1_778_000));
        assert_eq!(result.taxable_income, Yen::new(2_572_000));
        assert_eq!(result.marginal_rate_percent, 10);
        assert_eq!(result.base_income_tax, Yen::new(159_700));
        assert_eq!(result.reconstruction_tax, Yen::new(3_353));
        assert_eq!(result.total_tax, Yen::new(163_000));
        assert_eq!(result.filing_tax, Yen::new(163_000));
    }

    #[test]
    fn golden_reiwa8() {
        let result = calculate_income_tax(&golden_input(2026)).unwrap();
        assert_eq!(result.rules_label, "令和8年分");
        assert_eq!(result.income.business_income, Yen::new(4_350_000));
        assert_eq!(result.deductions.basic, Yen::new(1_040_000));
        assert_eq!(result.deductions.total, Yen::new(2_138_000));
        assert_eq!(result.taxable_income, Yen::new(2_212_000));
        assert_eq!(result.marginal_rate_percent, 10);
        assert_eq!(result.base_income_tax, Yen::new(123_700));
        assert_eq!(result.reconstruction_tax, Yen::new(2_597));
        assert_eq!(result.total_tax, Yen::new(126_200));
        assert_eq!(result.filing_tax, Yen::new(126_200));
    }

    #[test]
    fn result_has_sources_assumptions_and_disclaimer() {
        let result = calculate_income_tax(&golden_input(2025)).unwrap();
        assert_ne!(result.sources.len(), 0);
        assert!(result.sources.iter().all(|s| s.checked == "2026-12-24"));
        let mut laws: Vec<&str> = result.sources.iter().map(|s| s.law).collect();
        laws.sort_unstable();
        let before = laws.len();
        laws.dedup();
        assert_eq!(laws.len(), before, "sources must not have duplicates");
        assert_ne!(result.assumptions.len(), 0);
        assert!(
            result
                .assumptions
                .iter()
                .any(|a| a.contains("税額控除は含まない"))
        );
        assert_ne!(result.disclaimer, "");
        assert_eq!(result.disclaimer, DISCLAIMER);
    }

    #[test]
    fn unsupported_tax_year_is_rejected() {
        for year in [2024, 2027] {
            let err = calculate_income_tax(&minimal_input(year)).unwrap_err();
            assert_eq!(err, TaxError::UnsupportedTaxYear(year));
        }
    }

    #[test]
    fn zero_income_has_zero_tax_and_no_marginal_rate() {
        let result = calculate_income_tax(&minimal_input(2025)).unwrap();
        assert_eq!(result.taxable_income, Yen::ZERO);
        assert_eq!(result.marginal_rate_percent, 0);
        assert_eq!(result.base_income_tax, Yen::ZERO);
        assert_eq!(result.reconstruction_tax, Yen::ZERO);
        assert_eq!(result.total_tax, Yen::ZERO);
        assert_eq!(result.filing_tax, Yen::ZERO);
        // 所得 0 でも基礎控除は適用され、控除合計は基礎控除額。
        assert_eq!(result.deductions.basic, Yen::new(950_000));
    }

    #[test]
    fn taxable_income_is_floored_to_thousand_yen() {
        let mut input = minimal_input(2025);
        // 合計所得 3,000,999、基礎控除 880,000 -> 課税所得 2,120,000。
        input.misc_income = Yen::new(3_000_999);
        let result = calculate_income_tax(&input).unwrap();
        assert_eq!(result.deductions.basic, Yen::new(880_000));
        assert_eq!(result.taxable_income, Yen::new(2_120_000));
        // 2,120,000 * 10% - 97,500 = 114,500。
        assert_eq!(result.base_income_tax, Yen::new(114_500));
        // 114,500 * 21 / 1000 = 2,404.5 -> 2,404。
        assert_eq!(result.reconstruction_tax, Yen::new(2_404));
        // 116,904 -> 116,900。
        assert_eq!(result.total_tax, Yen::new(116_900));
    }

    #[test]
    fn refund_is_not_floored() {
        let mut input = minimal_input(2025);
        // 給与 5,000,000 -> 給与所得 3,560,000、基礎控除 680,000。
        input.salary_revenue = Yen::new(5_000_000);
        input.withholding_tax = Yen::new(200_000);
        let result = calculate_income_tax(&input).unwrap();
        assert_eq!(result.income.salary_income, Yen::new(3_560_000));
        assert_eq!(result.taxable_income, Yen::new(2_880_000));
        // 2,880,000 * 10% - 97,500 = 190,500、復興 4,000、合計 194,500。
        assert_eq!(result.base_income_tax, Yen::new(190_500));
        assert_eq!(result.reconstruction_tax, Yen::new(4_000));
        assert_eq!(result.total_tax, Yen::new(194_500));
        assert_eq!(result.filing_tax, Yen::new(-5_500));
    }

    #[test]
    fn filing_tax_is_floored_to_hundred_yen() {
        let mut input = minimal_input(2025);
        input.salary_revenue = Yen::new(5_000_000);
        input.withholding_tax = Yen::new(4_550);
        let result = calculate_income_tax(&input).unwrap();
        assert_eq!(result.total_tax, Yen::new(194_500));
        // 194,500 - 4,550 = 189,950 -> 189,900。
        assert_eq!(result.filing_tax, Yen::new(189_900));
    }

    #[test]
    fn blue_deduction_is_limited_to_business_income() {
        let mut input = minimal_input(2025);
        input.business_revenue = Yen::new(500_000);
        input.business_expenses = Yen::new(100_000);
        input.blue_deduction = BlueDeduction::SixtyFiveMan;
        let result = calculate_income_tax(&input).unwrap();
        assert_eq!(result.income.blue_deduction_applied, Yen::new(400_000));
        assert_eq!(result.income.business_income, Yen::ZERO);
        assert_eq!(result.income.total_income, Yen::ZERO);
    }

    #[test]
    fn business_loss_offsets_other_income() {
        let mut input = minimal_input(2025);
        input.business_revenue = Yen::new(1_000_000);
        input.business_expenses = Yen::new(2_000_000);
        input.misc_income = Yen::new(3_000_000);
        let result = calculate_income_tax(&input).unwrap();
        assert_eq!(result.income.business_income, Yen::new(-1_000_000));
        assert_eq!(result.income.total_income, Yen::new(2_000_000));
    }

    #[test]
    fn income_adjustment_reduces_salary_income() {
        let mut input = minimal_input(2025);
        input.salary_revenue = Yen::new(10_000_000);
        input.income_adjustment_eligible = true;
        let result = calculate_income_tax(&input).unwrap();
        assert_eq!(
            result.income.salary_income_before_adjustment,
            Yen::new(8_050_000)
        );
        assert_eq!(result.income.income_adjustment, Yen::new(150_000));
        assert_eq!(result.income.salary_income, Yen::new(7_900_000));
    }

    #[test]
    fn negative_input_is_rejected_with_field_name() {
        let mut input = minimal_input(2025);
        input.withholding_tax = Yen::new(-1);
        assert_eq!(
            calculate_income_tax(&input).unwrap_err(),
            TaxError::NegativeAmount {
                field: "withholding_tax",
                value: Yen::new(-1)
            }
        );

        let mut input = minimal_input(2025);
        input.medical.expenses = Yen::new(-5);
        assert_eq!(
            calculate_income_tax(&input).unwrap_err(),
            TaxError::NegativeAmount {
                field: "medical.expenses",
                value: Yen::new(-5)
            }
        );
    }

    #[test]
    fn overflow_is_reported() {
        let mut input = minimal_input(2025);
        input.salary_revenue = Yen::new(i64::MAX);
        input.misc_income = Yen::new(i64::MAX);
        assert_eq!(
            calculate_income_tax(&input).unwrap_err(),
            TaxError::Kernel(KernelError::Overflow)
        );
    }
}
