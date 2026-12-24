use serde::{Deserialize, Serialize};

use crate::{FxAmount, IsoDate, Yen};

use super::SecuritiesError;
use super::fx::{FxConversion, RecordKind, to_yen};
use super::types::{MAX_MEMO, SecuritiesAccount, SecuritiesInstrument, TransactionKind};

impl From<TransactionKind> for RecordKind {
    fn from(kind: TransactionKind) -> Self {
        match kind {
            TransactionKind::Buy => Self::Buy,
            TransactionKind::Sell => Self::Sell,
            TransactionKind::Redemption => Self::Redemption,
        }
    }
}

/// 取引の入力。金額・数量は検証前。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecuritiesTransaction {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 取引区分。
    pub kind: TransactionKind,
    /// 受渡日（譲渡の年分の基準）。
    pub trade_date: IsoDate,
    /// 約定日（円換算レートの基準。USD は必須で `trade_date` 以前、JPY は `None`）。
    pub contract_date: Option<IsoDate>,
    /// 株数・口数（`> 0`、整数）。
    pub quantity: i64,
    /// 1 株・1 口当たりの単価（元通貨の最小単位）。任意。
    pub price: Option<FxAmount>,
    /// 元通貨額（売買代金・償還金。`> 0`）。
    pub gross_amount: FxAmount,
    /// 手数料（元通貨、`>= 0`）。
    pub fee: FxAmount,
    /// 円換算のスナップショット（USD のとき必須、JPY のとき `None`）。
    pub fx: Option<FxConversion>,
    /// 源泉徴収税額（円、`>= 0`。特定口座・源泉徴収ありの売却時のみ）。
    pub withholding_tax: Yen,
    /// メモ（任意、256 文字以内）。
    pub memo: Option<String>,
}

/// 検証済みの取引。円換算額は作成時に計算して固定する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecuritiesTransaction {
    /// 取引 ID。
    pub id: i64,
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 取引区分。
    pub kind: TransactionKind,
    /// 受渡日（年分の基準）。
    pub trade_date: IsoDate,
    /// 約定日（円換算レートの基準。USD のみ）。
    pub contract_date: Option<IsoDate>,
    /// 株数・口数。
    pub quantity: i64,
    /// 1 株・1 口当たりの単価。任意。
    pub price: Option<FxAmount>,
    /// 元通貨額。
    pub gross_amount: FxAmount,
    /// 手数料（元通貨）。
    pub fee: FxAmount,
    /// 円換算のスナップショット。
    pub fx: Option<FxConversion>,
    /// 円換算した元通貨額（円）。
    pub yen_gross_amount: Yen,
    /// 円換算した手数料（円）。
    pub yen_fee: Yen,
    /// 源泉徴収税額（円）。
    pub withholding_tax: Yen,
    /// メモ。
    pub memo: Option<String>,
}

impl SecuritiesTransaction {
    /// 検証し、円換算額を計算した取引を作る。
    ///
    /// 通貨は銘柄の通貨と一致していること。円換算は [`to_yen`]（USD は
    /// `ExchangeRate` の `convert_floor` / `convert_ceil`）で行い、
    /// `yen_gross_amount` と `yen_fee` を記録に固定する。
    ///
    /// # Errors
    ///
    /// 通貨不一致、数量 `<= 0`、元通貨額 `<= 0`、手数料・源泉徴収税額の負値、
    /// 源泉徴収税額の口座区分違反、メモ長超過、レートの欠落・余分・不正。
    pub fn new(
        id: i64,
        input: NewSecuritiesTransaction,
        instrument: &SecuritiesInstrument,
        account: &SecuritiesAccount,
    ) -> Result<Self, SecuritiesError> {
        let draft = Self {
            id,
            account_id: input.account_id,
            instrument_id: input.instrument_id,
            kind: input.kind,
            trade_date: input.trade_date,
            contract_date: input.contract_date,
            quantity: input.quantity,
            price: input.price,
            gross_amount: input.gross_amount,
            fee: input.fee,
            fx: input.fx,
            yen_gross_amount: Yen::ZERO,
            yen_fee: Yen::ZERO,
            withholding_tax: input.withholding_tax,
            memo: input.memo,
        };
        let (yen_gross_amount, yen_fee) = check_transaction(&draft, instrument, account)?;
        Ok(Self {
            yen_gross_amount,
            yen_fee,
            ..draft
        })
    }
}

/// 取引の制約を検証し、円換算額（元通貨額・手数料）を再計算する。
///
/// `new` と `verify_securities_records` が共有する。
pub(crate) fn check_transaction(
    tx: &SecuritiesTransaction,
    instrument: &SecuritiesInstrument,
    account: &SecuritiesAccount,
) -> Result<(Yen, Yen), SecuritiesError> {
    ensure_currency(tx.gross_amount.currency(), instrument.currency)?;
    ensure_currency(tx.fee.currency(), instrument.currency)?;
    if let Some(price) = tx.price {
        ensure_currency(price.currency(), instrument.currency)?;
        if price.minor_units() < 0 {
            return Err(SecuritiesError::NegativeAmount {
                field: "price",
                value: price.minor_units(),
            });
        }
    }
    if tx.quantity <= 0 {
        return Err(SecuritiesError::InvalidQuantity(tx.quantity));
    }
    if tx.gross_amount.minor_units() <= 0 {
        return Err(SecuritiesError::NonPositiveAmount {
            field: "gross_amount",
            value: tx.gross_amount.minor_units(),
        });
    }
    if tx.fee.minor_units() < 0 {
        return Err(SecuritiesError::NegativeAmount {
            field: "fee",
            value: tx.fee.minor_units(),
        });
    }
    if tx.withholding_tax.as_i64() < 0 {
        return Err(SecuritiesError::NegativeAmount {
            field: "withholding_tax",
            value: tx.withholding_tax.as_i64(),
        });
    }
    if tx.withholding_tax.as_i64() > 0 && !account.kind.withholds_on_sale() {
        return Err(SecuritiesError::WithholdingNotAllowed {
            record: "securities_transaction",
            account: account.kind.as_str(),
        });
    }
    check_memo(tx.memo.as_deref())?;
    let record = RecordKind::from(tx.kind);
    let yen_gross_amount = to_yen(tx.gross_amount, tx.fx.as_ref(), record)?;
    let yen_fee = to_yen(tx.fee, tx.fx.as_ref(), record)?;
    match tx.gross_amount.currency() {
        crate::Currency::Usd => {
            let Some(contract_date) = tx.contract_date.as_ref() else {
                return Err(SecuritiesError::ContractDateRequired);
            };
            if *contract_date > tx.trade_date {
                return Err(SecuritiesError::ContractDateAfterTradeDate {
                    contract_date: contract_date.clone(),
                    trade_date: tx.trade_date.clone(),
                });
            }
        }
        crate::Currency::Jpy => {
            if tx.contract_date.is_some() {
                return Err(SecuritiesError::ContractDateNotAllowed);
            }
        }
    }
    Ok((yen_gross_amount, yen_fee))
}

/// 通貨が期待どおりかを確かめる。
pub(crate) fn ensure_currency(
    actual: crate::Currency,
    expected: crate::Currency,
) -> Result<(), SecuritiesError> {
    if actual != expected {
        return Err(SecuritiesError::CurrencyMismatch { expected, actual });
    }
    Ok(())
}

/// メモの長さ（256 文字以内）を確かめる。
pub(crate) fn check_memo(memo: Option<&str>) -> Result<(), SecuritiesError> {
    if let Some(memo) = memo
        && memo.chars().count() > MAX_MEMO
    {
        return Err(SecuritiesError::MemoTooLong);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
