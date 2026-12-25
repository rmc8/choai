use crate::Currency;
use crate::fx::{FxRounding, RateKind};
use crate::securities::types::InstrumentKind;

use super::*;

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn instrument(kind: InstrumentKind, currency: Currency) -> SecuritiesInstrument {
    SecuritiesInstrument {
        id: 10,
        symbol: "RSU".to_owned(),
        name: "RSU 株式".to_owned(),
        kind,
        currency,
    }
}

fn fx() -> FxConversion {
    FxConversion {
        rate_date: date("2026-12-23"),
        kind: RateKind::Ttm,
        source: "mufg".to_owned(),
        numerator: 15_025,
        denominator: 100,
        rounding: FxRounding::Floor,
    }
}

fn cost_fx() -> FxConversion {
    FxConversion {
        kind: RateKind::Tts,
        numerator: 15_000,
        ..fx()
    }
}

fn usd_input() -> NewRsuVest {
    NewRsuVest {
        account_id: 1,
        instrument_id: 10,
        vested_on: date("2026-12-23"),
        shares: 10,
        fair_value: Some(FxAmount::new(Currency::Usd, 12_000)),
        gross_amount: FxAmount::new(Currency::Usd, 120_000),
        fx: Some(fx()),
        cost_fx: Some(cost_fx()),
        foreign_tax: FxAmount::new(Currency::Usd, 0),
        memo: None,
    }
}

#[test]
fn creates_usd_rsu_vest() {
    let vest = RsuVest::new(
        1,
        usd_input(),
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap();
    // 給与算入額: 1,200.00 USD × 150.25 (TTM) = 180,300 円。
    assert_eq!(vest.yen_amount, Yen::new(180_300));
    // 取得費: 1,200.00 USD × 150.00 (TTS) = 180,000 円。
    assert_eq!(vest.yen_cost_amount, Yen::new(180_000));
}

#[test]
fn allows_gross_different_from_shares_times_fair_value() {
    // 端数株・現金精算で金額が一致しないケースを許す。
    let mut input = usd_input();
    input.gross_amount = FxAmount::new(Currency::Usd, 120_001);
    let vest = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap();
    assert_eq!(vest.shares, 10);
    assert_eq!(vest.yen_amount, Yen::new(180_301));
    assert_eq!(vest.yen_cost_amount, Yen::new(180_001));
}

#[test]
fn rejects_non_equity_instrument() {
    for kind in [InstrumentKind::MutualFund, InstrumentKind::Mmf] {
        let mut input = usd_input();
        input.fx = None;
        input.cost_fx = None;
        input.fair_value = None;
        input.gross_amount = FxAmount::new(Currency::Jpy, 100_000);
        let error = RsuVest::new(1, input, &instrument(kind, Currency::Jpy)).unwrap_err();
        assert!(
            matches!(error, SecuritiesError::RsuInstrumentNotAllowed(_)),
            "kind={}",
            kind.as_str()
        );
    }
}

#[test]
fn accepts_domestic_rsu() {
    let input = NewRsuVest {
        account_id: 1,
        instrument_id: 10,
        vested_on: date("2026-12-23"),
        shares: 100,
        fair_value: Some(FxAmount::new(Currency::Jpy, 2_500)),
        gross_amount: FxAmount::new(Currency::Jpy, 250_000),
        fx: None,
        cost_fx: None,
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        memo: None,
    };
    let vest = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
    )
    .unwrap();
    assert_eq!(vest.yen_amount, Yen::new(250_000));
    assert_eq!(vest.yen_cost_amount, Yen::new(250_000));
}

#[test]
fn rejects_bad_shares_amount_and_fair_value() {
    let mut input = usd_input();
    input.shares = 0;
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert_eq!(error, SecuritiesError::InvalidQuantity(0));

    let mut input = usd_input();
    input.gross_amount = FxAmount::new(Currency::Usd, 0);
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert!(matches!(error, SecuritiesError::NonPositiveAmount { .. }));

    let mut input = usd_input();
    input.fair_value = Some(FxAmount::new(Currency::Usd, -1));
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SecuritiesError::NegativeAmount {
            field: "fair_value",
            ..
        }
    ));
}

#[test]
fn rejects_missing_fx_for_usd() {
    let mut input = usd_input();
    input.fx = None;
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert_eq!(error, SecuritiesError::RateRequired(Currency::Usd));
}

#[test]
fn rejects_missing_cost_fx_for_usd() {
    let mut input = usd_input();
    input.cost_fx = None;
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert_eq!(error, SecuritiesError::RsuCostRateRequired);
}

#[test]
fn enforces_rate_kind_for_salary_and_cost() {
    // 給与算入額（fx）に TTS は不可。
    let mut input = usd_input();
    input.fx = Some(cost_fx());
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::RateKindNotAllowed {
            record: "rsu_salary",
            kind: "tts",
        }
    );

    // 取得費（cost_fx）に TTM は不可。
    let mut input = usd_input();
    input.cost_fx = Some(fx());
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::RateKindNotAllowed {
            record: "rsu_cost",
            kind: "ttm",
        }
    );

    // JPY に cost_fx は不可。
    let mut input = NewRsuVest {
        account_id: 1,
        instrument_id: 10,
        vested_on: date("2026-12-23"),
        shares: 100,
        fair_value: Some(FxAmount::new(Currency::Jpy, 2_500)),
        gross_amount: FxAmount::new(Currency::Jpy, 250_000),
        fx: None,
        cost_fx: Some(cost_fx()),
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        memo: None,
    };
    input.cost_fx = Some(cost_fx());
    let error = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
    )
    .unwrap_err();
    assert_eq!(error, SecuritiesError::RateNotAllowed);
}

#[test]
fn converts_foreign_tax_with_salary_ttm_rate() {
    let mut input = usd_input();
    input.foreign_tax = FxAmount::new(Currency::Usd, 12_000);
    let vest = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap();
    // 120.00 USD × 150.25 (TTM) = 18,030 円。
    assert_eq!(vest.foreign_tax, FxAmount::new(Currency::Usd, 12_000));
    assert_eq!(vest.yen_foreign_tax, Yen::new(18_030));
}

#[test]
fn rejects_foreign_tax_on_domestic_rsu() {
    let mut input = NewRsuVest {
        account_id: 1,
        instrument_id: 10,
        vested_on: date("2026-12-23"),
        shares: 100,
        fair_value: None,
        gross_amount: FxAmount::new(Currency::Jpy, 250_000),
        fx: None,
        cost_fx: None,
        foreign_tax: FxAmount::new(Currency::Jpy, 1_000),
        memo: None,
    };
    let err = RsuVest::new(
        1,
        input.clone(),
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
    )
    .unwrap_err();
    assert_eq!(err, SecuritiesError::ForeignTaxNotAllowed("listed_stock"));
    input.foreign_tax = FxAmount::new(Currency::Jpy, -1);
    let err = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
    )
    .unwrap_err();
    assert_eq!(
        err,
        SecuritiesError::NegativeAmount {
            field: "foreign_tax",
            value: -1
        }
    );
}

#[test]
fn rejects_foreign_tax_exceeding_gross() {
    let mut input = usd_input();
    input.foreign_tax = FxAmount::new(Currency::Usd, 120_001);
    let err = RsuVest::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
    )
    .unwrap_err();
    assert_eq!(
        err,
        SecuritiesError::ForeignTaxExceedsGross {
            tax: 120_001,
            gross: 120_000
        }
    );
}
