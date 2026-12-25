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
fn golden_income_seven_million_tax() {
    let mut input = minimal_input(2025);
    // 合計所得 7,580,000（基礎控除 580,000）→ 課税所得 7,000,000。
    input.misc_income = Yen::new(7_580_000);
    let result = calculate_income_tax(&input).unwrap();
    assert_eq!(result.deductions.basic, Yen::new(580_000));
    assert_eq!(result.taxable_income, Yen::new(7_000_000));
    assert_eq!(result.marginal_rate_percent, 23);
    // 7,000,000 * 23% - 636,000 = 974,000。
    assert_eq!(result.base_income_tax, Yen::new(974_000));
    // 974,000 * 21 / 1000 = 20,454。
    assert_eq!(result.reconstruction_tax, Yen::new(20_454));
    // 994,454 -> 994,400。
    assert_eq!(result.total_tax, Yen::new(994_400));
    assert_eq!(result.filing_tax, Yen::new(994_400));
}

#[test]
fn taxable_income_floors_after_deductions() {
    let mut input = minimal_input(2025);
    // 事業収入 1,234,567 - 基礎控除 950,000 - 社会保険 10,000 = 274,567 ->
    // 課税所得 274,000。
    input.business_revenue = Yen::new(1_234_567);
    input.social_insurance = Yen::new(10_000);
    let result = calculate_income_tax(&input).unwrap();
    assert_eq!(result.deductions.basic, Yen::new(950_000));
    assert_eq!(result.taxable_income, Yen::new(274_000));
    assert_eq!(result.base_income_tax, Yen::new(13_700));
    assert_eq!(result.reconstruction_tax, Yen::new(287));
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

fn securities(year: i32) -> crate::tax::SecuritiesTaxSummary {
    crate::tax::SecuritiesTaxSummary {
        tax_year: TaxYear::new(year).unwrap(),
        rsu_salary_revenue: Yen::ZERO,
        general_dividends: crate::tax::GeneralDividendIncome::default(),
        separate_listed_gain_before: Yen::ZERO,
        separate_listed_gain_after: Yen::ZERO,
        separate_dividend_before: Yen::ZERO,
        separate_dividend_after: Yen::ZERO,
        separate_interest_before: Yen::ZERO,
        separate_interest_after: Yen::ZERO,
        reported_withholding_tax: Yen::ZERO,
        foreign_tax_paid: Yen::ZERO,
        foreign_source_income: Yen::ZERO,
    }
}

fn extra() -> crate::tax::ForeignTaxCreditExtra {
    crate::tax::ForeignTaxCreditExtra::default()
}

#[test]
fn rsu_salary_revenue_matches_direct_salary_input() {
    let mut direct = minimal_input(2025);
    direct.salary_revenue = Yen::new(4_000_000);
    let expected = calculate_income_tax(&direct).unwrap();

    let mut input = minimal_input(2025);
    input.salary_revenue = Yen::new(3_000_000);
    let mut summary = securities(2025);
    summary.rsu_salary_revenue = Yen::new(1_000_000);
    let result = calculate_income_tax_with_securities(&input, &summary, &extra(), &[]).unwrap();

    assert_eq!(result.income.salary_revenue, Yen::new(4_000_000));
    assert_eq!(result.income.salary_income, expected.income.salary_income);
    assert_eq!(result.taxable_income, expected.taxable_income);
    assert_eq!(result.base_income_tax, expected.base_income_tax);
    assert_eq!(result.total_tax, expected.total_tax);
    assert_eq!(result.filing_tax, expected.filing_tax);
    assert_eq!(result.dividend_credit, Yen::ZERO);
    assert_eq!(result.separate_income_tax, Yen::ZERO);
}

#[test]
fn general_dividends_are_taxed_and_get_dividend_credit() {
    let input = minimal_input(2025);
    let mut summary = securities(2025);
    summary.general_dividends.domestic_stock = Yen::new(20_000_000);
    let result = calculate_income_tax_with_securities(&input, &summary, &extra(), &[]).unwrap();

    assert_eq!(result.income.total_income, Yen::new(20_000_000));
    assert_eq!(result.deductions.basic, Yen::new(580_000));
    assert_eq!(result.taxable_income, Yen::new(19_420_000));
    assert_eq!(result.marginal_rate_percent, 40);
    assert_eq!(result.comprehensive_income_tax, Yen::new(4_972_000));
    // 課税総所得金額等 19,420,000 → パターン4（S×5%）ではなくパターン3?
    // T=19,420,000、F=0、T−S−F=−580,000 <= 10,000,000 → パターン3:
    // B = 19,420,000 − 10,000,000 = 9,420,000、S のうち 9,420,000×5% + 残り 10,580,000×10%。
    assert_eq!(result.dividend_credit, Yen::new(1_529_000));
    assert_eq!(result.base_income_tax, Yen::new(4_972_000 - 1_529_000));
    assert_eq!(result.reconstruction_tax, Yen::new(72_303));
    assert_eq!(result.total_tax, Yen::new(3_515_300));
    assert_eq!(result.foreign_tax_credit.income_tax_credit, Yen::ZERO);
    assert!(
        result
            .sources
            .iter()
            .any(|source| source.law.contains("No.1250"))
    );
}

#[test]
fn separate_income_and_withholding_are_summed() {
    let mut input = minimal_input(2025);
    input.withholding_tax = Yen::new(10_000);
    let mut summary = securities(2025);
    summary.separate_listed_gain_before = Yen::new(1_500_000);
    summary.separate_listed_gain_after = Yen::new(1_500_000);
    summary.separate_dividend_before = Yen::new(200_000);
    summary.separate_dividend_after = Yen::new(200_000);
    summary.separate_interest_before = Yen::new(100_000);
    summary.separate_interest_after = Yen::new(100_000);
    summary.reported_withholding_tax = Yen::new(50_000);
    let result = calculate_income_tax_with_securities(&input, &summary, &extra(), &[]).unwrap();

    assert_eq!(result.separate_taxable_base, Yen::new(1_800_000));
    assert_eq!(result.separate_income_tax, Yen::new(270_000));
    assert_eq!(result.base_income_tax, Yen::new(270_000));
    assert_eq!(result.reconstruction_tax, Yen::new(5_670));
    assert_eq!(result.total_tax, Yen::new(275_600));
    assert_eq!(result.total_withholding_tax, Yen::new(60_000));
    // 275,600 − 60,000 = 215,600。
    assert_eq!(result.filing_tax, Yen::new(215_600));
}

#[test]
fn foreign_tax_credit_integrates_with_income_tax() {
    let input = minimal_input(2025);
    let mut summary = securities(2025);
    summary.separate_listed_gain_before = Yen::new(10_000_000);
    summary.separate_listed_gain_after = Yen::new(10_000_000);
    summary.foreign_source_income = Yen::new(5_000_000);
    summary.foreign_tax_paid = Yen::new(100_000);
    let result = calculate_income_tax_with_securities(&input, &summary, &extra(), &[]).unwrap();

    assert_eq!(result.base_income_tax, Yen::new(1_500_000));
    assert_eq!(result.reconstruction_tax, Yen::new(31_500));
    assert_eq!(
        result.foreign_tax_credit.income_tax_limit,
        Yen::new(750_000)
    );
    assert_eq!(
        result.foreign_tax_credit.reconstruction_tax_limit,
        Yen::new(15_750)
    );
    assert_eq!(
        result.foreign_tax_credit.income_tax_credit,
        Yen::new(100_000)
    );
    assert_eq!(result.total_tax, Yen::new(1_431_500));
    assert_eq!(result.filing_tax, Yen::new(1_431_500));
    assert!(
        result
            .sources
            .iter()
            .any(|source| source.law.contains("No.1240"))
    );
    // 出典は重複しない。
    let mut laws: Vec<&str> = result.sources.iter().map(|source| source.law).collect();
    laws.sort_unstable();
    let before = laws.len();
    laws.dedup();
    assert_eq!(laws.len(), before);
}

#[test]
fn securities_year_mismatch_is_rejected() {
    let input = minimal_input(2025);
    let summary = securities(2026);
    let error = calculate_income_tax_with_securities(&input, &summary, &extra(), &[]).unwrap_err();
    assert_eq!(
        error,
        TaxError::SecuritiesTaxYearMismatch {
            securities_year: 2026,
            tax_year: 2025,
        }
    );
}

#[test]
fn negative_securities_summary_is_rejected() {
    let input = minimal_input(2025);
    let mut summary = securities(2025);
    summary.rsu_salary_revenue = Yen::new(-1);
    let error = calculate_income_tax_with_securities(&input, &summary, &extra(), &[]).unwrap_err();
    assert_eq!(
        error,
        TaxError::NegativeAmount {
            field: "securities.rsu_salary_revenue",
            value: Yen::new(-1),
        }
    );
}

#[test]
fn carryover_credit_is_applied_to_income_tax_with_securities() {
    let input = minimal_input(2025);
    let mut summary = securities(2025);
    summary.separate_listed_gain_before = Yen::new(10_000_000);
    summary.separate_listed_gain_after = Yen::new(10_000_000);
    summary.foreign_source_income = Yen::new(5_000_000);
    // 全限度 990,750（所得税 750,000 + 復興 15,750 + 地方税 225,000）を
    // 1,005,000 が超過 → 超過額 14,250 を前年所得税余裕 20,000 から充当。
    summary.foreign_tax_paid = Yen::new(1_005_000);
    let carryovers = [crate::tax::ForeignTaxCarryover {
        year: TaxYear::new(2024).unwrap(),
        excess: Yen::ZERO,
        income_margin: Yen::new(20_000),
        prefectural_margin: Yen::ZERO,
        municipal_margin: Yen::ZERO,
    }];
    let result =
        calculate_income_tax_with_securities(&input, &summary, &extra(), &carryovers).unwrap();

    assert_eq!(
        result.foreign_tax_credit.income_tax_credit,
        Yen::new(750_000)
    );
    assert_eq!(
        result.foreign_tax_credit.carried_income_tax_credit,
        Yen::new(14_250)
    );
    assert_eq!(result.foreign_tax_credit.excess_current_year, Yen::ZERO);
    // 所得税 1,500,000 − (750,000 + 14,250) = 735,750。
    // 復興 31,500 − 15,750 = 15,750。合計 751,500。
    assert_eq!(result.total_tax, Yen::new(751_500));
    assert_eq!(result.filing_tax, Yen::new(751_500));
}
