use serde::{Deserialize, Serialize};

use crate::{FxAmount, IsoDate, Yen};

use super::SecuritiesError;
use super::fx::{FxConversion, RecordKind, to_yen};
use super::transaction::{check_memo, ensure_currency};
use super::types::{IncomeKind, SecuritiesAccount, SecuritiesInstrument};

/// 収益の入力。金額は検証前。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecuritiesIncome {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 収益区分。
    pub kind: IncomeKind,
    /// 支払日。
    pub paid_on: IsoDate,
    /// 元通貨額（収入金額。源泉税を差し引く前。`> 0`）。
    pub gross_amount: FxAmount,
    /// 外国源泉徴収税額（元通貨、`>= 0`。外国上場株式等のみ）。
    pub foreign_tax: FxAmount,
    /// 円換算のスナップショット（USD のとき必須、JPY のとき `None`）。
    pub fx: Option<FxConversion>,
    /// 国内源泉徴収税額（円、`>= 0`。NISA 以外で指定可）。
    pub withholding_tax: Yen,
    /// メモ（任意、256 文字以内）。
    pub memo: Option<String>,
}

/// 検証済みの収益。円換算額は作成時に計算して固定する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecuritiesIncome {
    /// 収益 ID。
    pub id: i64,
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 収益区分。
    pub kind: IncomeKind,
    /// 支払日。
    pub paid_on: IsoDate,
    /// 元通貨額（収入金額）。
    pub gross_amount: FxAmount,
    /// 外国源泉徴収税額（元通貨）。
    pub foreign_tax: FxAmount,
    /// 円換算のスナップショット。
    pub fx: Option<FxConversion>,
    /// 円換算した元通貨額（円）。
    pub yen_gross_amount: Yen,
    /// 円換算した外国源泉徴収税額（円）。
    pub yen_foreign_tax: Yen,
    /// 国内源泉徴収税額（円）。
    pub withholding_tax: Yen,
    /// メモ。
    pub memo: Option<String>,
}

impl SecuritiesIncome {
    /// 検証し、円換算額を計算した収益を作る。
    ///
    /// # Errors
    ///
    /// 通貨不一致、収益区分と銘柄区分の不整合、元通貨額 `<= 0`、外国源泉税の負値・上限超過・
    /// 対象外銘柄、元本払戻金への課税、NISA への源泉徴収、メモ長超過、レートの欠落・余分・不正。
    pub fn new(
        id: i64,
        input: NewSecuritiesIncome,
        instrument: &SecuritiesInstrument,
        account: &SecuritiesAccount,
    ) -> Result<Self, SecuritiesError> {
        let draft = Self {
            id,
            account_id: input.account_id,
            instrument_id: input.instrument_id,
            kind: input.kind,
            paid_on: input.paid_on,
            gross_amount: input.gross_amount,
            foreign_tax: input.foreign_tax,
            fx: input.fx,
            yen_gross_amount: Yen::ZERO,
            yen_foreign_tax: Yen::ZERO,
            withholding_tax: input.withholding_tax,
            memo: input.memo,
        };
        let (yen_gross_amount, yen_foreign_tax) = check_income(&draft, instrument, account)?;
        Ok(Self {
            yen_gross_amount,
            yen_foreign_tax,
            ..draft
        })
    }
}

/// 収益の制約を検証し、円換算額（元通貨額・外国源泉税）を再計算する。
///
/// `new` と `verify_securities_records` が共有する。
pub(crate) fn check_income(
    income: &SecuritiesIncome,
    instrument: &SecuritiesInstrument,
    account: &SecuritiesAccount,
) -> Result<(Yen, Yen), SecuritiesError> {
    ensure_currency(income.gross_amount.currency(), instrument.currency)?;
    ensure_currency(income.foreign_tax.currency(), instrument.currency)?;
    if !instrument.kind.allows_income(income.kind) {
        return Err(SecuritiesError::IncomeKindNotAllowed {
            instrument: instrument.kind.as_str(),
            income: income.kind.as_str(),
        });
    }
    if income.gross_amount.minor_units() <= 0 {
        return Err(SecuritiesError::NonPositiveAmount {
            field: "gross_amount",
            value: income.gross_amount.minor_units(),
        });
    }
    if income.foreign_tax.minor_units() < 0 {
        return Err(SecuritiesError::NegativeAmount {
            field: "foreign_tax",
            value: income.foreign_tax.minor_units(),
        });
    }
    if income.withholding_tax.as_i64() < 0 {
        return Err(SecuritiesError::NegativeAmount {
            field: "withholding_tax",
            value: income.withholding_tax.as_i64(),
        });
    }
    if income.foreign_tax.minor_units() > income.gross_amount.minor_units() {
        return Err(SecuritiesError::ForeignTaxExceedsGross {
            tax: income.foreign_tax.minor_units(),
            gross: income.gross_amount.minor_units(),
        });
    }
    if income.foreign_tax.minor_units() > 0 && !instrument.kind.is_foreign() {
        return Err(SecuritiesError::ForeignTaxNotAllowed(
            instrument.kind.as_str(),
        ));
    }
    if income.kind == IncomeKind::SpecialReturn
        && (income.withholding_tax.as_i64() > 0 || income.foreign_tax.minor_units() > 0)
    {
        return Err(SecuritiesError::SpecialReturnWithTax);
    }
    if income.withholding_tax.as_i64() > 0 && account.kind.is_tax_exempt() {
        return Err(SecuritiesError::WithholdingNotAllowed {
            record: "securities_income",
            account: account.kind.as_str(),
        });
    }
    check_memo(income.memo.as_deref())?;
    let yen_gross_amount = to_yen(income.gross_amount, income.fx.as_ref(), RecordKind::Income)?;
    let yen_foreign_tax = to_yen(income.foreign_tax, income.fx.as_ref(), RecordKind::Income)?;
    Ok((yen_gross_amount, yen_foreign_tax))
}

#[cfg(test)]
mod tests;
