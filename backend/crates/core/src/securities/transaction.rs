use serde::{Deserialize, Serialize};

use crate::{FxAmount, IsoDate, Yen};

use super::SecuritiesError;
use super::fx::{FxConversion, to_yen};
use super::types::{MAX_MEMO, SecuritiesAccount, SecuritiesInstrument, TransactionKind};

/// 取引の入力。金額・数量は検証前。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSecuritiesTransaction {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 取引区分。
    pub kind: TransactionKind,
    /// 受渡日（譲渡の年分・円換算日の基準。特定口座は受渡日）。
    pub trade_date: IsoDate,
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
    /// 受渡日。
    pub trade_date: IsoDate,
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
    let yen_gross_amount = to_yen(tx.gross_amount, tx.fx.as_ref())?;
    let yen_fee = to_yen(tx.fee, tx.fx.as_ref())?;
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
mod tests {
    use crate::fx::{FxRounding, RateKind};
    use crate::securities::FxConversion;
    use crate::securities::types::{AccountKind, InstrumentKind, SecuritiesAccount};
    use crate::{Currency, IsoDate};

    use super::*;

    fn date(value: &str) -> IsoDate {
        IsoDate::new(value).unwrap()
    }

    fn account(kind: AccountKind) -> SecuritiesAccount {
        SecuritiesAccount {
            id: 1,
            name: "口座".to_owned(),
            broker: "証券会社".to_owned(),
            kind,
        }
    }

    fn jpy_instrument() -> SecuritiesInstrument {
        SecuritiesInstrument {
            id: 10,
            symbol: "7203".to_owned(),
            name: "上場株式".to_owned(),
            kind: InstrumentKind::ListedStock,
            currency: Currency::Jpy,
        }
    }

    fn usd_instrument() -> SecuritiesInstrument {
        SecuritiesInstrument {
            id: 20,
            symbol: "VT".to_owned(),
            name: "海外ETF".to_owned(),
            kind: InstrumentKind::ForeignListedStock,
            currency: Currency::Usd,
        }
    }

    fn fx(rounding: FxRounding) -> FxConversion {
        FxConversion {
            rate_date: date("2026-12-23"),
            kind: RateKind::Ttm,
            source: "mufg".to_owned(),
            numerator: 15_025,
            denominator: 100,
            rounding,
        }
    }

    fn jpy_input() -> NewSecuritiesTransaction {
        NewSecuritiesTransaction {
            account_id: 1,
            instrument_id: 10,
            kind: TransactionKind::Buy,
            trade_date: date("2026-12-23"),
            quantity: 100,
            price: Some(FxAmount::new(Currency::Jpy, 2_500)),
            gross_amount: FxAmount::new(Currency::Jpy, 250_000),
            fee: FxAmount::new(Currency::Jpy, 500),
            fx: None,
            withholding_tax: Yen::ZERO,
            memo: None,
        }
    }

    fn usd_input(kind: TransactionKind) -> NewSecuritiesTransaction {
        NewSecuritiesTransaction {
            account_id: 1,
            instrument_id: 20,
            kind,
            trade_date: date("2026-12-23"),
            quantity: 10,
            price: Some(FxAmount::new(Currency::Usd, 12_000)),
            gross_amount: FxAmount::new(Currency::Usd, 120_000),
            fee: FxAmount::new(Currency::Usd, 100),
            fx: Some(fx(FxRounding::Floor)),
            withholding_tax: Yen::ZERO,
            memo: None,
        }
    }

    #[test]
    fn creates_jpy_transaction() {
        let tx = SecuritiesTransaction::new(
            1,
            jpy_input(),
            &jpy_instrument(),
            &account(AccountKind::General),
        )
        .unwrap();
        assert_eq!(tx.yen_gross_amount, Yen::new(250_000));
        assert_eq!(tx.yen_fee, Yen::new(500));
        assert!(tx.fx.is_none());
    }

    #[test]
    fn creates_usd_transaction_with_floor() {
        let tx = SecuritiesTransaction::new(
            2,
            usd_input(TransactionKind::Buy),
            &usd_instrument(),
            &account(AccountKind::General),
        )
        .unwrap();
        // 120,000 セント = 1,200.00 USD × 150.25 = 180,300 円。手数料 100 セント = 1 USD → 150 円。
        assert_eq!(tx.yen_gross_amount, Yen::new(180_300));
        assert_eq!(tx.yen_fee, Yen::new(150));
    }

    #[test]
    fn usd_rounding_ceil_rounds_up_each_amount() {
        let mut input = usd_input(TransactionKind::Buy);
        input.gross_amount = FxAmount::new(Currency::Usd, 1);
        input.fee = FxAmount::new(Currency::Usd, 1);
        input.price = None;
        input.fx = Some(fx(FxRounding::Ceil));
        let tx =
            SecuritiesTransaction::new(3, input, &usd_instrument(), &account(AccountKind::General))
                .unwrap();
        // 1 セント = 0.01 USD × 150.25 = 1.5025 円 → 切上げ 2 円。
        assert_eq!(tx.yen_gross_amount, Yen::new(2));
        assert_eq!(tx.yen_fee, Yen::new(2));
    }

    #[test]
    fn rejects_currency_mismatch() {
        let mut input = jpy_input();
        input.gross_amount = FxAmount::new(Currency::Usd, 100);
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
                .unwrap_err();
        assert_eq!(
            error,
            SecuritiesError::CurrencyMismatch {
                expected: Currency::Jpy,
                actual: Currency::Usd,
            }
        );
    }

    #[test]
    fn rejects_price_currency_mismatch() {
        let mut input = jpy_input();
        input.price = Some(FxAmount::new(Currency::Usd, 100));
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
                .unwrap_err();
        assert!(matches!(error, SecuritiesError::CurrencyMismatch { .. }));
    }

    #[test]
    fn rejects_non_positive_quantity_and_gross() {
        for (quantity, gross) in [(0, 100), (-1, 100), (1, 0), (1, -100)] {
            let mut input = jpy_input();
            input.quantity = quantity;
            input.gross_amount = FxAmount::new(Currency::Jpy, gross);
            let error = SecuritiesTransaction::new(
                1,
                input,
                &jpy_instrument(),
                &account(AccountKind::General),
            )
            .unwrap_err();
            if quantity <= 0 {
                assert_eq!(error, SecuritiesError::InvalidQuantity(quantity));
            } else {
                assert!(matches!(error, SecuritiesError::NonPositiveAmount { .. }));
            }
        }
    }

    #[test]
    fn rejects_negative_fee() {
        let mut input = jpy_input();
        input.fee = FxAmount::new(Currency::Jpy, -1);
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
                .unwrap_err();
        assert!(matches!(
            error,
            SecuritiesError::NegativeAmount { field: "fee", .. }
        ));
    }

    #[test]
    fn withholding_allowed_only_for_specified_withholding() {
        for kind in [
            AccountKind::General,
            AccountKind::SpecifiedNoWithholding,
            AccountKind::Nisa,
        ] {
            let mut input = jpy_input();
            input.withholding_tax = Yen::new(100);
            let error = SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(kind))
                .unwrap_err();
            assert!(
                matches!(error, SecuritiesError::WithholdingNotAllowed { .. }),
                "kind={}",
                kind.as_str()
            );
        }
        let mut input = jpy_input();
        input.withholding_tax = Yen::new(100);
        assert!(
            SecuritiesTransaction::new(
                1,
                input,
                &jpy_instrument(),
                &account(AccountKind::SpecifiedWithholding),
            )
            .is_ok()
        );
    }

    #[test]
    fn requires_fx_for_usd_and_rejects_fx_for_jpy() {
        let mut input = usd_input(TransactionKind::Buy);
        input.fx = None;
        let error =
            SecuritiesTransaction::new(1, input, &usd_instrument(), &account(AccountKind::General))
                .unwrap_err();
        assert_eq!(error, SecuritiesError::RateRequired(Currency::Usd));

        let mut input = jpy_input();
        input.fx = Some(fx(FxRounding::Floor));
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
                .unwrap_err();
        assert_eq!(error, SecuritiesError::RateNotAllowed);
    }

    #[test]
    fn rejects_too_long_memo_and_accepts_boundary() {
        let mut input = jpy_input();
        input.memo = Some("あ".repeat(256));
        assert!(
            SecuritiesTransaction::new(
                1,
                input.clone(),
                &jpy_instrument(),
                &account(AccountKind::General),
            )
            .is_ok()
        );
        input.memo = Some("あ".repeat(257));
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
                .unwrap_err();
        assert_eq!(error, SecuritiesError::MemoTooLong);
    }

    #[test]
    fn redemption_without_price_is_allowed() {
        let mut input = jpy_input();
        input.kind = TransactionKind::Redemption;
        input.price = None;
        let tx =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
                .unwrap();
        assert!(tx.price.is_none());
        assert_eq!(tx.kind, TransactionKind::Redemption);
    }
}
