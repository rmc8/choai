//! 第三表（分離課税用）の欄マッピング。

use super::{FieldId, FilingError, FilingField, FilingForm, field};
use crate::securities::ListedSecuritiesTaxResult;
use crate::tax::TaxCalculationResult;
use crate::{Yen, floor_to, mul_div_floor};

pub(super) struct ThirdResult {
    pub(super) fields: Vec<FilingField>,
    pub(super) tax_total: Yen,
}

pub(super) fn build(
    tax: &TaxCalculationResult,
    securities: &ListedSecuritiesTaxResult,
) -> Result<ThirdResult, FilingError> {
    let mut listed_proceeds = Yen::ZERO;
    for group in &securities.disposal.groups {
        if group.reported {
            listed_proceeds = listed_proceeds.checked_add(group.proceeds)?;
        }
    }
    let mut listed_dividend_proceeds = Yen::ZERO;
    for group in &securities.dividends.groups {
        if group.reported {
            listed_dividend_proceeds = listed_dividend_proceeds.checked_add(group.gross_amount)?;
        }
    }

    let taxable_comprehensive = tax.taxable_income;
    let taxable_listed_gain = floor_to(securities.listed_gain_after.max(Yen::ZERO), 1_000)?;
    let dividend_after = securities
        .dividend_income_after
        .checked_add(securities.interest_income_after)?;
    let taxable_listed_dividends = floor_to(dividend_after.max(Yen::ZERO), 1_000)?;
    let tax_comprehensive = tax.comprehensive_income_tax;
    let tax_listed_gain = mul_div_floor(taxable_listed_gain, 15, 100)?;
    let tax_listed_dividends = mul_div_floor(taxable_listed_dividends, 15, 100)?;
    let tax_total = tax_comprehensive
        .checked_add(tax_listed_gain)?
        .checked_add(tax_listed_dividends)?;

    let mut carryover_out = Yen::ZERO;
    for loss in &securities.carryover_out {
        carryover_out = carryover_out.checked_add(loss.amount)?;
    }

    let f = |id: FieldId, amount: Yen| field(FilingForm::Third, id, amount);
    let fields = vec![
        f(FieldId::ThirdListedProceeds, listed_proceeds),
        f(
            FieldId::ThirdListedDividendProceeds,
            listed_dividend_proceeds,
        ),
        f(
            FieldId::ThirdListedGain,
            securities.listed_gain_after_offset,
        ),
        f(
            FieldId::ThirdListedDividendIncome,
            securities.dividend_income_after_offset,
        ),
        f(FieldId::ThirdTaxableComprehensive, taxable_comprehensive),
        f(FieldId::ThirdTaxableListedGain, taxable_listed_gain),
        f(
            FieldId::ThirdTaxableListedDividends,
            taxable_listed_dividends,
        ),
        f(FieldId::ThirdTaxComprehensive, tax_comprehensive),
        f(FieldId::ThirdTaxListedGain, tax_listed_gain),
        f(FieldId::ThirdTaxListedDividends, tax_listed_dividends),
        f(FieldId::ThirdTaxTotal, tax_total),
        f(
            FieldId::ThirdCarryoverUsedOnGain,
            securities.carryover_used_on_listed_gain,
        ),
        f(FieldId::ThirdCarryoverOut, carryover_out),
        f(
            FieldId::ThirdCarryoverUsedOnDividends,
            securities.carryover_used_on_dividends,
        ),
        f(
            FieldId::ThirdListedWithholdingTax,
            securities.disposal.reported_withholding_tax,
        ),
    ];
    Ok(ThirdResult { fields, tax_total })
}
