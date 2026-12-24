//! 所得税の計算（令和7年分・令和8年分）。
//!
//! 給与所得・事業所得・雑所得、所得控除、課税所得、所得税、復興特別所得税、
//! 申告納税額（または還付額）を純粋関数として計算する。年分ごとの定数は
//! `reiwa7.rs` / `reiwa8.rs` に閉じ込め、すべての定数に出典を持たせる。
//!
//! 消費税・住民税・税額控除（住宅ローン控除等）・申告書の欄番号マッピングは
//! このモジュールの範囲外。

mod calculate;
mod deductions;
mod reiwa7;
mod reiwa8;
mod rules;
mod salary;
mod types;

use thiserror::Error;

use crate::{KernelError, Yen};

pub use calculate::calculate_income_tax;
pub use rules::{TaxRules, rules_for};
pub use types::{
    BlueDeduction, DeductionBreakdown, IncomeBreakdown, IncomeTaxInput, LifeInsurancePaid,
    LifeInsuranceSpecial, MedicalExpenseInput, MedicalMethod, TaxCalculationResult,
};

/// `tax` のエラー。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum TaxError {
    /// 対応していない年分。
    #[error("対応していない年分です: {0}")]
    UnsupportedTaxYear(i32),
    /// 入力が負の値。
    #[error("入力が負の値です: {field}={value:?}")]
    NegativeAmount {
        /// 入力項目名。
        field: &'static str,
        /// 入力値。
        value: Yen,
    },
    /// `kernel` のエラー。
    #[error(transparent)]
    Kernel(#[from] KernelError),
}

/// 金額が 0 以上であることを確かめる。
///
/// # Errors
///
/// 負のとき [`TaxError::NegativeAmount`]。
pub(crate) fn ensure_non_negative(field: &'static str, value: Yen) -> Result<(), TaxError> {
    if value < Yen::ZERO {
        Err(TaxError::NegativeAmount { field, value })
    } else {
        Ok(())
    }
}
