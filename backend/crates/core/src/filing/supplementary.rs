//! 付表（上場株式等に係る譲渡損失の損益通算及び繰越控除用）の欄マッピング。
//!
//! 付表の金額は「赤字の金額は△を付けないで書く」ため、すべて非負で返す。

use super::{FieldId, FilingError, FilingField, FilingForm, field};
use crate::Yen;
use crate::securities::ListedSecuritiesTaxResult;

pub(super) struct SupplementaryResult {
    pub(super) fields: Vec<FilingField>,
    pub(super) requires_supplementary: bool,
}

pub(super) fn build(
    securities: &ListedSecuritiesTaxResult,
) -> Result<SupplementaryResult, FilingError> {
    let listed_gain = securities.disposal.listed_gain;
    let listed_loss_before = if listed_gain < Yen::ZERO {
        Yen::ZERO.checked_sub(listed_gain)?
    } else {
        Yen::ZERO
    };
    // ① は赤字でも△を付けないため、損失年は絶対値（正の損失額）。
    let listed_gain_before = if listed_gain < Yen::ZERO {
        listed_loss_before
    } else {
        listed_gain
    };
    // ③ = min(①, ②)。損失年は①=②=損失額、利益年は②=0 なので ② に等しい。
    let loss_before_offset = listed_loss_before;
    let dividend_before_offset = securities
        .dividends
        .separate_dividend_income
        .checked_add(securities.dividends.separate_interest_income)?;
    let (loss_after_offset, dividend_after_offset) = if loss_before_offset > dividend_before_offset
    {
        (
            loss_before_offset.checked_sub(dividend_before_offset)?,
            Yen::ZERO,
        )
    } else {
        (
            Yen::ZERO,
            dividend_before_offset.checked_sub(loss_before_offset)?,
        )
    };
    let two_years_ago_year = securities.tax_year.year() - 2;
    let previous_year = securities.tax_year.year() - 1;
    let mut remain_two_years_ago = Yen::ZERO;
    let mut remain_previous = Yen::ZERO;
    for loss in &securities.carryover_out {
        if loss.year.year() == two_years_ago_year {
            remain_two_years_ago = remain_two_years_ago.checked_add(loss.amount)?;
        } else if loss.year.year() == previous_year {
            remain_previous = remain_previous.checked_add(loss.amount)?;
        }
    }
    let used_on_gain = securities.carryover_used_on_listed_gain;
    let used_on_dividends = securities.carryover_used_on_dividends;
    let carryover_out = loss_after_offset
        .checked_add(remain_two_years_ago)?
        .checked_add(remain_previous)?;
    let dividend_after_carryover = if dividend_after_offset > used_on_dividends {
        dividend_after_offset.checked_sub(used_on_dividends)?
    } else {
        Yen::ZERO
    };
    let requires_supplementary = [
        listed_loss_before,
        loss_after_offset,
        remain_two_years_ago,
        remain_previous,
        used_on_gain,
        used_on_dividends,
        carryover_out,
    ]
    .iter()
    .any(|amount| *amount != Yen::ZERO);

    let f = |id: FieldId, amount: Yen| field(FilingForm::ListedLossSupplementary, id, amount);
    let mut fields = vec![
        f(FieldId::SuppListedGainBeforeOffset, listed_gain_before),
        f(FieldId::SuppListedLossBeforeOffset, listed_loss_before),
        f(FieldId::SuppOffsetLossBefore, loss_before_offset),
        f(FieldId::SuppDividendBeforeOffset, dividend_before_offset),
        f(FieldId::SuppListedLossAfterOffset, loss_after_offset),
        f(FieldId::SuppDividendAfterOffset, dividend_after_offset),
        f(FieldId::SuppCarryoverRemainYearMinus2, remain_two_years_ago),
        f(FieldId::SuppCarryoverRemainPrevious, remain_previous),
        f(FieldId::SuppCarryoverUsedOnGain, used_on_gain),
        f(FieldId::SuppCarryoverUsedOnDividends, used_on_dividends),
        f(FieldId::SuppCarryoverOut, carryover_out),
        f(
            FieldId::SuppDividendAfterCarryover,
            dividend_after_carryover,
        ),
    ];
    if !requires_supplementary {
        // 付表を作成しない年は全欄 0 で返す（Q8）。
        for field in &mut fields {
            field.amount = Yen::ZERO;
        }
    }
    Ok(SupplementaryResult {
        fields,
        requires_supplementary,
    })
}
