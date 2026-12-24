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

fn fx_with_kind(kind: RateKind, rounding: FxRounding) -> FxConversion {
    FxConversion {
        rate_date: date("2026-12-23"),
        kind,
        source: "mufg".to_owned(),
        numerator: 15_025,
        denominator: 100,
        rounding,
    }
}

fn fx(rounding: FxRounding) -> FxConversion {
    fx_with_kind(RateKind::Ttm, rounding)
}

fn jpy_input() -> NewSecuritiesTransaction {
    NewSecuritiesTransaction {
        account_id: 1,
        instrument_id: 10,
        kind: TransactionKind::Buy,
        trade_date: date("2026-12-23"),
        contract_date: None,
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
    let kind_rate = match kind {
        TransactionKind::Buy => RateKind::Tts,
        TransactionKind::Sell | TransactionKind::Redemption => RateKind::Ttb,
    };
    NewSecuritiesTransaction {
        account_id: 1,
        instrument_id: 20,
        kind,
        trade_date: date("2026-12-24"),
        contract_date: Some(date("2026-12-23")),
        quantity: 10,
        price: Some(FxAmount::new(Currency::Usd, 12_000)),
        gross_amount: FxAmount::new(Currency::Usd, 120_000),
        fee: FxAmount::new(Currency::Usd, 100),
        fx: Some(fx_with_kind(kind_rate, FxRounding::Floor)),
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
    input.fx = Some(fx_with_kind(RateKind::Tts, FxRounding::Ceil));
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
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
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
        let error =
            SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(kind)).unwrap_err();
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
fn requires_contract_date_for_usd_and_rejects_after_trade_date() {
    let mut input = usd_input(TransactionKind::Sell);
    input.contract_date = None;
    let error =
        SecuritiesTransaction::new(1, input, &usd_instrument(), &account(AccountKind::General))
            .unwrap_err();
    assert_eq!(error, SecuritiesError::ContractDateRequired);

    let mut input = usd_input(TransactionKind::Sell);
    input.trade_date = date("2026-12-22");
    let error =
        SecuritiesTransaction::new(1, input, &usd_instrument(), &account(AccountKind::General))
            .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::ContractDateAfterTradeDate {
            contract_date: date("2026-12-23"),
            trade_date: date("2026-12-22"),
        }
    );
}

#[test]
fn rejects_contract_date_for_jpy() {
    let mut input = jpy_input();
    input.contract_date = Some(date("2026-12-23"));
    let error =
        SecuritiesTransaction::new(1, input, &jpy_instrument(), &account(AccountKind::General))
            .unwrap_err();
    assert_eq!(error, SecuritiesError::ContractDateNotAllowed);
}

#[test]
fn enforces_rate_kind_by_transaction_kind() {
    // 売却に TTS は不可。
    let mut input = usd_input(TransactionKind::Sell);
    input.fx = Some(fx_with_kind(RateKind::Tts, FxRounding::Floor));
    let error =
        SecuritiesTransaction::new(1, input, &usd_instrument(), &account(AccountKind::General))
            .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::RateKindNotAllowed {
            record: "sell",
            kind: "tts",
        }
    );

    // 買付に TTM は不可。
    let mut input = usd_input(TransactionKind::Buy);
    input.fx = Some(fx(FxRounding::Floor));
    let error =
        SecuritiesTransaction::new(1, input, &usd_instrument(), &account(AccountKind::General))
            .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::RateKindNotAllowed {
            record: "buy",
            kind: "ttm",
        }
    );

    // 償還は TTB。
    let input = usd_input(TransactionKind::Redemption);
    assert!(
        SecuritiesTransaction::new(1, input, &usd_instrument(), &account(AccountKind::General))
            .is_ok()
    );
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
