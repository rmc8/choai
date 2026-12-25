//! 所得税の計算（令和7年分・令和8年分）。
//!
//! 給与所得・事業所得・雑所得、所得控除、課税所得、所得税、復興特別所得税、
//! 申告納税額（または還付額）を純粋関数として計算する。年分ごとの定数は
//! `reiwa7.rs` / `reiwa8.rs` に閉じ込め、すべての定数に出典を持たせる。
//!
//! 消費税・住民税・税額控除（住宅ローン控除等）・申告書の欄番号マッピングは
//! このモジュールの範囲外。

mod calculate;
mod consumption;
mod credits;
mod deductions;
mod foreign;
mod portfolio;
mod reiwa7;
mod reiwa8;
mod resident;
mod rules;
mod salary;
mod types;

use thiserror::Error;

use crate::{KernelError, Yen};

pub use calculate::{calculate_income_tax, calculate_income_tax_with_securities};
pub use consumption::{
    ConsumptionMethod, ConsumptionTaxInput, ConsumptionTaxResult, SimplifiedBusinessClass,
    SimplifiedSaleInput, calculate_consumption_tax,
};
pub use credits::{
    HousingCategory, HousingLoanCreditInput, HousingLoanCreditResult, calculate_housing_loan_credit,
};
pub use foreign::calculate_foreign_tax_credit;
pub use portfolio::dividend_credit;
pub use resident::{
    FurusatoDeductionBreakdown, FurusatoLimitResult, ResidentTaxInput, ResidentTaxResult,
    calculate_resident_tax, estimate_furusato_limit,
};
pub use rules::{TaxRules, rules_for};
pub use types::{
    BlueDeduction, CarryoverUsed, DeductionBreakdown, ForeignTaxCarryover, ForeignTaxCreditExtra,
    ForeignTaxCreditInput, ForeignTaxCreditResult, GeneralDividendIncome, IncomeBreakdown,
    IncomeTaxInput, LifeInsurancePaid, LifeInsuranceSpecial, LocalTaxResidence,
    MedicalExpenseInput, MedicalMethod, SecuritiesTaxSummary, TaxCalculationResult,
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
    /// 証券サマリーの年分が所得税入力と一致しない。
    #[error("証券サマリーの年分 {securities_year} が所得税の年分 {tax_year} と一致しません")]
    SecuritiesTaxYearMismatch {
        /// 証券サマリーの年分。
        securities_year: i32,
        /// 所得税入力の年分。
        tax_year: i32,
    },
    /// 外国税額控除の繰越年分が対象年分の前年以前 3 年内にない。
    #[error("外国税額控除の繰越年 {year} は年分 {tax_year} の前年以前 3 年内にありません")]
    ForeignTaxCarryoverOutOfRange {
        /// 繰越年分。
        year: i32,
        /// 対象年分。
        tax_year: i32,
    },
    /// 同じ年の外国税額控除の繰越が重複している。
    #[error("外国税額控除の繰越年が重複しています: {0}")]
    ForeignTaxCarryoverDuplicate(i32),
    /// 外国税額控除の繰越が全項目 0。
    #[error("外国税額控除の繰越が全項目 0 です: {0}")]
    ForeignTaxCarryoverEmpty(i32),
    /// 所得税の限界税率が有効なブラケット値でない。
    #[error("所得税の限界税率が不正です: {0}%（0 / 5 / 10 / 20 / 23 / 33 / 40 / 45 のみ）")]
    InvalidMarginalRate(u8),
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
