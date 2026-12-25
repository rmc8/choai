//! 第一表の欄マッピング。

use super::{FieldId, FilingError, FilingField, FilingForm, field};
use crate::Yen;
use crate::tax::TaxCalculationResult;

pub(super) fn build(
    tax: &TaxCalculationResult,
    third_total_tax: Option<Yen>,
) -> Result<Vec<FilingField>, FilingError> {
    let dividend_total = tax.general_dividends.total()?;
    let taxable_income = tax.taxable_income;
    let tax_on_taxable_income = third_total_tax.unwrap_or(tax.comprehensive_income_tax);
    let total_income_tax = tax.base_income_tax.checked_add(tax.reconstruction_tax)?;
    let foreign_credit_total = tax
        .foreign_tax_credit
        .income_tax_credit
        .checked_add(tax.foreign_tax_credit.reconstruction_tax_credit)?
        .checked_add(tax.foreign_tax_credit.carried_income_tax_credit)?;
    let tax_to_pay = if tax.filing_tax > Yen::ZERO {
        tax.filing_tax
    } else {
        Yen::ZERO
    };
    let tax_refund = if tax.filing_tax < Yen::ZERO {
        Yen::ZERO.checked_sub(tax.filing_tax)?
    } else {
        Yen::ZERO
    };
    let f = |id: FieldId, amount: Yen| field(FilingForm::First, id, amount);
    Ok(vec![
        f(FieldId::FirstSalaryRevenue, tax.income.salary_revenue),
        f(FieldId::FirstInterestIncome, Yen::ZERO),
        f(FieldId::FirstDividendIncome, dividend_total),
        f(FieldId::FirstSalaryIncome, tax.income.salary_income),
        f(FieldId::FirstIncomeTotal, tax.income.total_income),
        f(FieldId::FirstDeductionTotal, tax.deductions.total),
        f(FieldId::FirstTaxableIncome, taxable_income),
        f(FieldId::FirstTaxOnTaxableIncome, tax_on_taxable_income),
        f(FieldId::FirstDividendCredit, tax.dividend_credit),
        f(FieldId::FirstIncomeTaxAfterCredits, tax.base_income_tax),
        f(FieldId::FirstBaseIncomeTax, tax.base_income_tax),
        f(FieldId::FirstReconstructionTax, tax.reconstruction_tax),
        f(FieldId::FirstTotalIncomeTax, total_income_tax),
        f(FieldId::FirstForeignTaxCredit, foreign_credit_total),
        f(FieldId::FirstWithholdingTax, tax.total_withholding_tax),
        f(FieldId::FirstTaxPayable, tax.filing_tax),
        f(FieldId::FirstPrepaidTax, Yen::ZERO),
        f(FieldId::FirstTaxToPay, tax_to_pay),
        f(FieldId::FirstTaxRefund, tax_refund),
    ])
}
