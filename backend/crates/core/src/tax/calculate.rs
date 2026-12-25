use crate::{Yen, floor_to, mul_div_floor};

use crate::tax::deductions::{donation_deduction, earthquake_deduction, medical_deduction};
use crate::tax::foreign::calculate_foreign_tax_credit;
use crate::tax::portfolio::dividend_credit;
use crate::tax::rules::TaxRules;
use crate::tax::types::{
    BlueDeduction, DeductionBreakdown, ForeignTaxCarryover, ForeignTaxCreditExtra,
    ForeignTaxCreditInput, ForeignTaxCreditResult, GeneralDividendIncome, IncomeBreakdown,
    IncomeTaxInput, LifeInsuranceSpecial, MedicalMethod, SecuritiesTaxSummary,
    TaxCalculationResult,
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

    let income = compute_income(
        input,
        rules,
        input.salary_revenue,
        GeneralDividendIncome::default(),
    )?;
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
        general_dividends: GeneralDividendIncome::default(),
        comprehensive_income_tax: base_income_tax,
        separate_income_tax: Yen::ZERO,
        dividend_credit: Yen::ZERO,
        separate_taxable_base: Yen::ZERO,
        foreign_tax_credit: ForeignTaxCreditResult::zero(rules.tax_year()),
        total_withholding_tax: input.withholding_tax,
        sources: rules.sources().to_vec(),
        assumptions,
        disclaimer: DISCLAIMER,
    })
}

/// 2a/2b の結果と外国税額控除を接続して所得税全体（総合課税分＋分離課税分）を計算する。
///
/// RSU の給与算入額を給与収入に加算し、総合課税配当所得を総所得金額に算入、
/// 配当控除・分離課税・外国税額控除（法令どおりの 3 年繰越を含む）を統合する。
/// 未接続の [`calculate_income_tax`] の結果は変わらない。
///
/// # Errors
///
/// 既存の [`TaxError`]、証券サマリーの年分不一致
/// ([`TaxError::SecuritiesTaxYearMismatch`])、証券サマリーの負値
/// ([`TaxError::NegativeAmount`])、外国税額控除の繰越エラー、金額のオーバーフロー。
pub fn calculate_income_tax_with_securities(
    input: &IncomeTaxInput,
    securities: &SecuritiesTaxSummary,
    foreign_tax_credit: &ForeignTaxCreditExtra,
    carryovers: &[ForeignTaxCarryover],
) -> Result<TaxCalculationResult, TaxError> {
    let rules = TaxRules::for_year(input.tax_year)?;
    validate_input(input)?;
    validate_securities(securities, foreign_tax_credit)?;
    if securities.tax_year != input.tax_year {
        return Err(TaxError::SecuritiesTaxYearMismatch {
            securities_year: securities.tax_year.year(),
            tax_year: input.tax_year.year(),
        });
    }

    let salary_revenue = input
        .salary_revenue
        .checked_add(securities.rsu_salary_revenue)?;
    let general_dividends = securities.general_dividends;
    let general_dividend_total = general_dividends.total()?;
    let income = compute_income(input, rules, salary_revenue, general_dividends)?;
    let deductions = compute_deductions(input, rules, income.total_income)?;

    let taxable_base = income
        .total_income
        .checked_sub(deductions.total)?
        .max(Yen::ZERO);
    let taxable_income = floor_to(taxable_base, 1_000)?;

    let (marginal_rate_percent, comprehensive_income_tax) =
        comprehensive_tax(rules, taxable_income)?;

    let separate_dividend_raw = securities
        .separate_dividend_after
        .checked_add(securities.separate_interest_after)?;
    let separate_listed_base =
        floor_to(securities.separate_listed_gain_after.max(Yen::ZERO), 1_000)?;
    let separate_dividend_base = floor_to(separate_dividend_raw.max(Yen::ZERO), 1_000)?;
    let separate_taxable_base = separate_listed_base.checked_add(separate_dividend_base)?;
    let separate_income_tax = mul_div_floor(separate_listed_base, 15, 100)?
        .checked_add(mul_div_floor(separate_dividend_base, 15, 100)?)?;

    let calculated_tax = comprehensive_income_tax.checked_add(separate_income_tax)?;
    let credit = dividend_credit(taxable_income, separate_taxable_base, general_dividends)?;
    let dividend_credit = credit.min(calculated_tax);
    let base_income_tax = calculated_tax.checked_sub(dividend_credit)?;
    let reconstruction_tax = mul_div_floor(
        base_income_tax,
        rules.reconstruction_numerator,
        rules.reconstruction_denominator,
    )?;

    let foreign_tax_credit = connect_foreign_credit(
        input.tax_year,
        income.total_income,
        base_income_tax,
        reconstruction_tax,
        securities,
        foreign_tax_credit,
        carryovers,
    )?;
    let total_withholding_tax = input
        .withholding_tax
        .checked_add(securities.reported_withholding_tax)?;
    let (total_tax, filing_tax) = settle_tax(
        base_income_tax,
        reconstruction_tax,
        &foreign_tax_credit,
        total_withholding_tax,
    )?;

    let mut assumptions = assumptions(input, rules, income.income_adjustment);
    connection_assumptions(
        &mut assumptions,
        general_dividend_total,
        securities,
        carryovers,
    );
    let mut sources = rules.sources().to_vec();
    append_unique_sources(&mut sources, &foreign_tax_credit.sources);
    append_unique_source(
        &mut sources,
        crate::SourceRef {
            law: "国税庁 No.1250 配当所得があるとき(配当控除)",
            url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1250.htm",
            checked: "2026-12-25",
        },
    );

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
        general_dividends,
        comprehensive_income_tax,
        separate_income_tax,
        dividend_credit,
        separate_taxable_base,
        foreign_tax_credit,
        total_withholding_tax,
        sources,
        assumptions,
        disclaimer: DISCLAIMER,
    })
}

fn comprehensive_tax(rules: &TaxRules, taxable_income: Yen) -> Result<(u8, Yen), TaxError> {
    if taxable_income == Yen::ZERO {
        return Ok((0_u8, Yen::ZERO));
    }
    let bracket = rules.bracket_for(taxable_income);
    let tax = mul_div_floor(taxable_income, i64::from(bracket.rate_percent), 100)?
        .checked_sub(bracket.deduction)?;
    Ok((bracket.rate_percent, tax))
}

fn connect_foreign_credit(
    tax_year: crate::TaxYear,
    total_income: Yen,
    base_income_tax: Yen,
    reconstruction_tax: Yen,
    securities: &SecuritiesTaxSummary,
    extra: &ForeignTaxCreditExtra,
    carryovers: &[ForeignTaxCarryover],
) -> Result<ForeignTaxCreditResult, TaxError> {
    // 合計所得金額・所得総額は各種繰越控除前。分離課税の譲渡損失は 0 扱い。
    let separate_listed_before = securities.separate_listed_gain_before.max(Yen::ZERO);
    let total_income_amount = total_income
        .checked_add(separate_listed_before)?
        .checked_add(securities.separate_dividend_before)?
        .checked_add(securities.separate_interest_before)?;
    let foreign_income = securities
        .foreign_source_income
        .checked_add(extra.rsu_foreign_income)?;
    let foreign_tax_paid = securities
        .foreign_tax_paid
        .checked_add(extra.rsu_foreign_tax_paid)?;
    calculate_foreign_tax_credit(&ForeignTaxCreditInput {
        tax_year,
        income_tax_before_credit: base_income_tax,
        reconstruction_tax_before_credit: reconstruction_tax,
        total_income_amount,
        foreign_income,
        foreign_tax_paid,
        local_tax_residence: extra.local_tax_residence,
        carryovers,
    })
}

fn settle_tax(
    base_income_tax: Yen,
    reconstruction_tax: Yen,
    foreign_tax_credit: &ForeignTaxCreditResult,
    total_withholding_tax: Yen,
) -> Result<(Yen, Yen), TaxError> {
    let income_tax_after_foreign = base_income_tax
        .checked_sub(foreign_tax_credit.total_income_tax_credit()?)?
        .max(Yen::ZERO);
    let reconstruction_tax_after_foreign = reconstruction_tax
        .checked_sub(foreign_tax_credit.reconstruction_tax_credit)?
        .max(Yen::ZERO);
    let total_tax = floor_to(
        income_tax_after_foreign.checked_add(reconstruction_tax_after_foreign)?,
        100,
    )?;
    let difference = total_tax.checked_sub(total_withholding_tax)?;
    let filing_tax = if difference > Yen::ZERO {
        floor_to(difference, 100)?
    } else {
        difference
    };
    Ok((total_tax, filing_tax))
}

fn connection_assumptions(
    assumptions: &mut Vec<String>,
    general_dividend_total: Yen,
    securities: &SecuritiesTaxSummary,
    carryovers: &[ForeignTaxCarryover],
) {
    assumptions.push("RSU の給与算入額を給与収入に加算".to_string());
    assumptions.push(
        "総合課税選択の配当所得を総所得金額に算入し、配当控除を算出所得税額の範囲で適用"
            .to_string(),
    );
    assumptions.push(
        "分離課税の課税標準は 1,000 円未満切捨て、所得税 15%、復興特別所得税 2.1%（1 円未満切捨て）"
            .to_string(),
    );
    if general_dividend_total > Yen::ZERO {
        assumptions.push("配当控除は No.1250 の 4 パターンで計算".to_string());
    }
    let foreign_applies = !carryovers.is_empty()
        || securities.foreign_tax_paid > Yen::ZERO
        || securities.foreign_source_income > Yen::ZERO;
    if foreign_applies {
        assumptions.push("外国税額控除は法令どおりの限度額・充当順・3 年繰越で計算".to_string());
        assumptions.push("地方税の控除額は所得税計算には含めない".to_string());
    } else {
        assumptions.push("外国税額控除は適用しない".to_string());
    }
}

fn append_unique_sources(target: &mut Vec<crate::SourceRef>, extra: &[crate::SourceRef]) {
    for source in extra {
        append_unique_source(target, *source);
    }
}

fn append_unique_source(target: &mut Vec<crate::SourceRef>, source: crate::SourceRef) {
    if !target
        .iter()
        .any(|existing| existing.law == source.law && existing.url == source.url)
    {
        target.push(source);
    }
}

fn validate_securities(
    securities: &SecuritiesTaxSummary,
    extra: &ForeignTaxCreditExtra,
) -> Result<(), TaxError> {
    let general = securities.general_dividends;
    let fields = [
        (
            "securities.rsu_salary_revenue",
            securities.rsu_salary_revenue,
        ),
        (
            "securities.general_dividends.domestic_stock",
            general.domestic_stock,
        ),
        (
            "securities.general_dividends.fund_distribution",
            general.fund_distribution,
        ),
        ("securities.general_dividends.foreign", general.foreign),
        (
            "securities.separate_dividend_before",
            securities.separate_dividend_before,
        ),
        (
            "securities.separate_dividend_after",
            securities.separate_dividend_after,
        ),
        (
            "securities.separate_interest_before",
            securities.separate_interest_before,
        ),
        (
            "securities.separate_interest_after",
            securities.separate_interest_after,
        ),
        (
            "securities.reported_withholding_tax",
            securities.reported_withholding_tax,
        ),
        ("securities.foreign_tax_paid", securities.foreign_tax_paid),
        (
            "securities.foreign_source_income",
            securities.foreign_source_income,
        ),
        ("extra.rsu_foreign_income", extra.rsu_foreign_income),
        ("extra.rsu_foreign_tax_paid", extra.rsu_foreign_tax_paid),
    ];
    for (field, value) in fields {
        ensure_non_negative(field, value)?;
    }
    Ok(())
}

/// 給与所得・事業所得・雑所得と合計所得金額を計算する。
fn compute_income(
    input: &IncomeTaxInput,
    rules: &TaxRules,
    salary_revenue: Yen,
    general_dividends: GeneralDividendIncome,
) -> Result<IncomeBreakdown, TaxError> {
    let salary_income_before_adjustment = rules.salary_income(salary_revenue)?;
    let income_adjustment = if input.income_adjustment_eligible {
        rules.income_adjustment(salary_revenue)?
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
        .checked_add(general_dividends.total()?)?
        .max(Yen::ZERO);

    Ok(IncomeBreakdown {
        salary_revenue,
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
mod tests;
