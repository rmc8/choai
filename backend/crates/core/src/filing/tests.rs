//! 欄マッピングのテスト。

use super::*;
use crate::securities::{
    AccountKind, AccountReporting, CarryoverLoss, DividendTaxationEntry, DividendTaxationMethod,
    IncomeKind, InstrumentKind, ListedSecuritiesTaxInput, SecuritiesAccount, SecuritiesIncome,
    SecuritiesInstrument, SecuritiesTransaction, TransactionKind, calculate_listed_securities_tax,
};
use crate::tax::{
    BlueDeduction, ForeignTaxCreditExtra, IncomeTaxInput, LifeInsurancePaid, MedicalExpenseInput,
    calculate_income_tax, calculate_income_tax_with_securities,
};
use crate::{Currency, FxAmount, IsoDate, TaxYear, Yen};

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
}

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn zero_life_insurance() -> LifeInsurancePaid {
    LifeInsurancePaid {
        general_new: Yen::ZERO,
        general_old: Yen::ZERO,
        medical_care: Yen::ZERO,
        pension_new: Yen::ZERO,
        pension_old: Yen::ZERO,
    }
}

fn minimal_tax_input(tax_year: i32) -> IncomeTaxInput {
    IncomeTaxInput {
        tax_year: year(tax_year),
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

fn account(id: i64, kind: AccountKind) -> SecuritiesAccount {
    SecuritiesAccount {
        id,
        name: format!("口座{id}"),
        broker: "証券会社".to_string(),
        kind,
    }
}

fn instrument(id: i64, kind: InstrumentKind) -> SecuritiesInstrument {
    SecuritiesInstrument {
        id,
        symbol: format!("JP{id}"),
        name: format!("銘柄{id}"),
        kind,
        currency: Currency::Jpy,
    }
}

#[expect(clippy::too_many_arguments, reason = "テストの取引生成ヘルパ")]
fn tx(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    kind: TransactionKind,
    trade_date: &str,
    quantity: i64,
    gross: i64,
    fee: i64,
    withholding: i64,
) -> SecuritiesTransaction {
    SecuritiesTransaction {
        id,
        account_id,
        instrument_id,
        kind,
        trade_date: date(trade_date),
        contract_date: None,
        quantity,
        price: None,
        gross_amount: FxAmount::new(Currency::Jpy, gross),
        fee: FxAmount::new(Currency::Jpy, fee),
        fx: None,
        yen_gross_amount: Yen::new(gross),
        yen_fee: Yen::new(fee),
        withholding_tax: Yen::new(withholding),
        memo: None,
    }
}

fn income(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    kind: IncomeKind,
    paid_on: &str,
    gross: i64,
    withholding: i64,
) -> SecuritiesIncome {
    SecuritiesIncome {
        id,
        account_id,
        instrument_id,
        kind,
        paid_on: date(paid_on),
        gross_amount: FxAmount::new(Currency::Jpy, gross),
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        fx: None,
        yen_gross_amount: Yen::new(gross),
        yen_foreign_tax: Yen::ZERO,
        withholding_tax: Yen::new(withholding),
        memo: None,
    }
}

struct Case {
    accounts: Vec<SecuritiesAccount>,
    instruments: Vec<SecuritiesInstrument>,
    transactions: Vec<SecuritiesTransaction>,
    income: Vec<SecuritiesIncome>,
    reporting: Vec<(i64, AccountReporting)>,
    dividend_taxation: Vec<DividendTaxationEntry>,
    dividend_method: DividendTaxationMethod,
    carryovers: Vec<CarryoverLoss>,
}

impl Case {
    fn new() -> Self {
        Self {
            accounts: vec![account(1, AccountKind::SpecifiedNoWithholding)],
            instruments: vec![instrument(10, InstrumentKind::ListedStock)],
            transactions: Vec::new(),
            income: Vec::new(),
            reporting: Vec::new(),
            dividend_taxation: Vec::new(),
            dividend_method: DividendTaxationMethod::Separate,
            carryovers: Vec::new(),
        }
    }

    fn securities(&self, tax_year: i32) -> ListedSecuritiesTaxResult {
        calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
            tax_year: year(tax_year),
            accounts: &self.accounts,
            instruments: &self.instruments,
            transactions: &self.transactions,
            rsu_vests: &[],
            income: &self.income,
            reporting: &self.reporting,
            dividend_taxation: &self.dividend_taxation,
            dividend_method: self.dividend_method,
            carryover_losses: &self.carryovers,
        })
        .unwrap()
    }
}

fn map_with_salary(
    tax_year: i32,
    salary: i64,
    securities: &ListedSecuritiesTaxResult,
) -> FilingMapping {
    let mut input = minimal_tax_input(tax_year);
    input.salary_revenue = Yen::new(salary);
    let summary = securities.to_tax_summary();
    let tax = calculate_income_tax_with_securities(
        &input,
        &summary,
        &ForeignTaxCreditExtra::default(),
        &[],
    )
    .unwrap();
    map_filing(&FilingMappingInput {
        tax: &tax,
        securities: Some(securities),
    })
    .unwrap()
}

fn amount(mapping: &FilingMapping, id: FieldId) -> Yen {
    mapping
        .fields
        .iter()
        .find(|field| field.field == id)
        .unwrap_or_else(|| panic!("{} is missing", id.as_str()))
        .amount
}

#[test]
fn gain_and_dividend_maps_third_and_first() {
    let mut case = Case::new();
    case.transactions = vec![
        tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-03-01",
            100,
            100_000,
            0,
            0,
        ),
        tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2025-09-01",
            100,
            150_000,
            0,
            0,
        ),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2025-12-01",
        20_000,
        3_063,
    )];
    let securities = case.securities(2025);
    let mapping = map_with_salary(2025, 5_000_000, &securities);

    assert_eq!(
        amount(&mapping, FieldId::ThirdListedProceeds),
        Yen::new(150_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedDividendProceeds),
        Yen::new(20_000)
    );
    assert_eq!(amount(&mapping, FieldId::ThirdListedGain), Yen::new(50_000));
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedDividendIncome),
        Yen::new(20_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxableListedGain),
        Yen::new(50_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxableListedDividends),
        Yen::new(20_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxListedGain),
        Yen::new(7_500)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxListedDividends),
        Yen::new(3_000)
    );
    let tax_comprehensive = amount(&mapping, FieldId::ThirdTaxComprehensive);
    let tax_total = amount(&mapping, FieldId::ThirdTaxTotal);
    assert_eq!(
        tax_total,
        tax_comprehensive
            .checked_add(Yen::new(7_500))
            .unwrap()
            .checked_add(Yen::new(3_000))
            .unwrap()
    );
    assert_eq!(
        amount(&mapping, FieldId::FirstTaxOnTaxableIncome),
        tax_total
    );
    assert_eq!(
        amount(&mapping, FieldId::FirstTaxableIncome),
        amount(&mapping, FieldId::ThirdTaxableComprehensive)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedWithholdingTax),
        Yen::new(0)
    );
    // 付表は全欄 0、提出不要。
    assert!(!mapping.requires_supplementary);
    for field in &mapping.fields {
        if field.form == FilingForm::ListedLossSupplementary {
            assert_eq!(field.amount, Yen::ZERO, "{}", field.field.as_str());
        }
    }
}

#[test]
fn loss_is_offset_against_dividends_and_carried_forward() {
    let mut case = Case::new();
    case.transactions = vec![
        tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-03-01",
            100,
            200_000,
            0,
            0,
        ),
        tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2025-09-01",
            100,
            150_000,
            0,
            0,
        ),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2025-12-01",
        20_000,
        4_063,
    )];
    let securities = case.securities(2025);
    let mapping = map_with_salary(2025, 5_000_000, &securities);

    assert_eq!(
        amount(&mapping, FieldId::SuppListedGainBeforeOffset),
        Yen::new(50_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppListedLossBeforeOffset),
        Yen::new(50_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppOffsetLossBefore),
        Yen::new(50_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppDividendBeforeOffset),
        Yen::new(20_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppListedLossAfterOffset),
        Yen::new(30_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppDividendAfterOffset),
        Yen::ZERO
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppCarryoverOut),
        Yen::new(30_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppDividendAfterCarryover),
        Yen::ZERO
    );
    assert!(mapping.requires_supplementary);
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedGain),
        Yen::new(-30_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedDividendIncome),
        Yen::ZERO
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdCarryoverOut),
        Yen::new(30_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdCarryoverUsedOnGain),
        Yen::ZERO
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdCarryoverUsedOnDividends),
        Yen::ZERO
    );
    assert_eq!(amount(&mapping, FieldId::ThirdTaxableListedGain), Yen::ZERO);
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxableListedDividends),
        Yen::ZERO
    );
    assert_eq!(amount(&mapping, FieldId::ThirdTaxListedGain), Yen::ZERO);
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxListedDividends),
        Yen::ZERO
    );
}

#[test]
fn loss_fully_offset_by_dividends_leaves_no_carryover() {
    let mut case = Case::new();
    case.transactions = vec![
        tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-03-01",
            100,
            200_000,
            0,
            0,
        ),
        tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2025-09-01",
            100,
            190_000,
            0,
            0,
        ),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2025-12-01",
        20_000,
        4_063,
    )];
    let securities = case.securities(2025);
    let mapping = map_with_salary(2025, 5_000_000, &securities);
    assert_eq!(
        amount(&mapping, FieldId::SuppListedLossAfterOffset),
        Yen::ZERO
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppDividendAfterOffset),
        Yen::new(10_000)
    );
    assert_eq!(amount(&mapping, FieldId::SuppCarryoverOut), Yen::ZERO);
    assert!(mapping.requires_supplementary);
    assert_eq!(amount(&mapping, FieldId::ThirdListedGain), Yen::ZERO);
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedDividendIncome),
        Yen::new(10_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxableListedDividends),
        Yen::new(10_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxListedDividends),
        Yen::new(1_500)
    );
}

#[test]
fn prior_carryover_is_applied_to_gain() {
    let mut case = Case::new();
    case.transactions = vec![
        tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-03-01",
            100,
            100_000,
            0,
            0,
        ),
        tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2025-09-01",
            100,
            200_000,
            0,
            0,
        ),
    ];
    case.carryovers = vec![CarryoverLoss {
        year: year(2024),
        amount: Yen::new(80_000),
    }];
    let securities = case.securities(2025);
    let mapping = map_with_salary(2025, 5_000_000, &securities);

    assert_eq!(
        amount(&mapping, FieldId::ThirdCarryoverUsedOnGain),
        Yen::new(80_000)
    );
    assert_eq!(amount(&mapping, FieldId::ThirdCarryoverOut), Yen::ZERO);
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxableListedGain),
        Yen::new(20_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdTaxListedGain),
        Yen::new(3_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppCarryoverUsedOnGain),
        Yen::new(80_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppCarryoverRemainPrevious),
        Yen::ZERO
    );
    assert_eq!(amount(&mapping, FieldId::SuppCarryoverOut), Yen::ZERO);
    assert!(mapping.requires_supplementary);
}

#[test]
fn unused_prior_loss_remains_in_supplementary() {
    let mut case = Case::new();
    case.carryovers = vec![CarryoverLoss {
        year: year(2024),
        amount: Yen::new(80_000),
    }];
    let securities = case.securities(2025);
    let mapping = map_with_salary(2025, 5_000_000, &securities);
    assert_eq!(
        amount(&mapping, FieldId::SuppCarryoverRemainPrevious),
        Yen::new(80_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::SuppCarryoverOut),
        Yen::new(80_000)
    );
    assert_eq!(
        amount(&mapping, FieldId::ThirdCarryoverOut),
        Yen::new(80_000)
    );
    assert!(mapping.requires_supplementary);
}

#[test]
fn no_securities_returns_first_form_only() {
    let mut input = minimal_tax_input(2025);
    input.salary_revenue = Yen::new(5_000_000);
    let tax = calculate_income_tax(&input).unwrap();
    let mapping = map_filing(&FilingMappingInput {
        tax: &tax,
        securities: None,
    })
    .unwrap();
    assert_eq!(mapping.fields.len(), 19);
    assert!(
        mapping
            .fields
            .iter()
            .all(|field| field.form == FilingForm::First)
    );
    assert!(!mapping.requires_supplementary);
    assert_eq!(
        amount(&mapping, FieldId::FirstTaxableIncome),
        tax.taxable_income
    );
    assert_eq!(
        amount(&mapping, FieldId::FirstTaxOnTaxableIncome),
        tax.comprehensive_income_tax
    );
    assert_eq!(
        amount(&mapping, FieldId::FirstTaxableIncome),
        tax.taxable_income
    );
    assert_eq!(
        amount(&mapping, FieldId::FirstIncomeTaxAfterCredits),
        tax.base_income_tax
    );
}

#[test]
fn general_dividends_map_to_first_dividend_and_credit() {
    let mut case = Case::new();
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2025-12-01",
        50_000,
        10_157,
    )];
    case.dividend_method = DividendTaxationMethod::General;
    let securities = case.securities(2025);
    assert_eq!(
        securities.to_tax_summary().general_dividends.domestic_stock,
        Yen::new(50_000)
    );
    let mapping = map_with_salary(2025, 5_000_000, &securities);
    assert_eq!(
        amount(&mapping, FieldId::FirstDividendIncome),
        Yen::new(50_000)
    );
    assert!(amount(&mapping, FieldId::FirstDividendCredit) > Yen::ZERO);
    assert_eq!(amount(&mapping, FieldId::ThirdListedGain), Yen::ZERO);
    assert_eq!(
        amount(&mapping, FieldId::ThirdListedDividendIncome),
        Yen::ZERO
    );
    assert!(!mapping.requires_supplementary);
    // 差引所得税額 = ㉜ - 配当控除。
    assert_eq!(
        amount(&mapping, FieldId::FirstIncomeTaxAfterCredits),
        amount(&mapping, FieldId::FirstTaxOnTaxableIncome)
            .checked_sub(amount(&mapping, FieldId::FirstDividendCredit))
            .unwrap()
    );
}

#[test]
fn keys_are_unique_and_ordered_by_form() {
    let mut case = Case::new();
    case.transactions = vec![
        tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-03-01",
            100,
            100_000,
            0,
            0,
        ),
        tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2025-09-01",
            100,
            150_000,
            0,
            0,
        ),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2025-12-01",
        20_000,
        3_063,
    )];
    let securities = case.securities(2025);
    let mapping = map_with_salary(2025, 5_000_000, &securities);
    assert_eq!(mapping.fields.len(), 19 + 15 + 12);
    let mut keys = std::collections::HashSet::new();
    for field in &mapping.fields {
        assert!(
            keys.insert(field.field),
            "duplicate {}",
            field.field.as_str()
        );
        assert_eq!(field.form, field.field.form());
        assert_eq!(field.label, field.field.label());
    }
    let mut seen_third = false;
    let mut seen_supp = false;
    for field in &mapping.fields {
        match field.form {
            FilingForm::First => assert!(!seen_third && !seen_supp),
            FilingForm::Third => {
                seen_third = true;
                assert!(!seen_supp);
            }
            FilingForm::ListedLossSupplementary => seen_supp = true,
        }
    }
    // 第一表 ㊻ = ㊹ + ㊺、㊷ = ㊹（災害減免 0）。
    assert_eq!(
        amount(&mapping, FieldId::FirstTotalIncomeTax),
        amount(&mapping, FieldId::FirstBaseIncomeTax)
            .checked_add(amount(&mapping, FieldId::FirstReconstructionTax))
            .unwrap()
    );
    assert_eq!(
        amount(&mapping, FieldId::FirstIncomeTaxAfterCredits),
        amount(&mapping, FieldId::FirstBaseIncomeTax)
    );
}

#[test]
fn foreign_tax_credit_flows_to_first_form() {
    let mut input = minimal_tax_input(2025);
    input.salary_revenue = Yen::new(5_000_000);
    let summary = crate::tax::SecuritiesTaxSummary {
        tax_year: year(2025),
        rsu_salary_revenue: Yen::ZERO,
        general_dividends: crate::tax::GeneralDividendIncome::default(),
        separate_listed_gain_before: Yen::ZERO,
        separate_listed_gain_after: Yen::ZERO,
        separate_dividend_before: Yen::ZERO,
        separate_dividend_after: Yen::ZERO,
        separate_interest_before: Yen::ZERO,
        separate_interest_after: Yen::ZERO,
        reported_withholding_tax: Yen::ZERO,
        foreign_tax_paid: Yen::new(10_000),
        foreign_source_income: Yen::new(100_000),
    };
    let tax = calculate_income_tax_with_securities(
        &input,
        &summary,
        &ForeignTaxCreditExtra::default(),
        &[],
    )
    .unwrap();
    let mapping = map_filing(&FilingMappingInput {
        tax: &tax,
        securities: None,
    })
    .unwrap();
    let credit = amount(&mapping, FieldId::FirstForeignTaxCredit);
    assert!(credit > Yen::ZERO);
    assert_eq!(
        credit,
        tax.foreign_tax_credit
            .income_tax_credit
            .checked_add(tax.foreign_tax_credit.reconstruction_tax_credit)
            .unwrap()
            .checked_add(tax.foreign_tax_credit.carried_income_tax_credit)
            .unwrap()
    );
    assert_eq!(amount(&mapping, FieldId::FirstWithholdingTax), Yen::ZERO);
    // 申告納税額と 52・53 の関係。
    let payable = amount(&mapping, FieldId::FirstTaxPayable);
    let to_pay = amount(&mapping, FieldId::FirstTaxToPay);
    let refund = amount(&mapping, FieldId::FirstTaxRefund);
    if payable > Yen::ZERO {
        assert_eq!(to_pay, payable);
        assert_eq!(refund, Yen::ZERO);
    } else {
        assert_eq!(to_pay, Yen::ZERO);
        assert_eq!(refund, Yen::ZERO.checked_sub(payable).unwrap());
    }
}
