use super::*;
use crate::fx::{NewFxRate, RateOrigin, RateRequest, select_rate};

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn conversion(rounding: FxRounding) -> FxConversion {
    FxConversion {
        rate_date: date("2026-12-23"),
        kind: RateKind::Ttm,
        source: "mufg".to_owned(),
        numerator: 15_025,
        denominator: 100,
        rounding,
    }
}

#[test]
fn jpy_passes_through_without_conversion() {
    let amount = FxAmount::new(Currency::Jpy, 123_456);
    assert_eq!(
        to_yen(amount, None, RecordKind::Income).unwrap(),
        Yen::new(123_456)
    );
}

#[test]
fn jpy_rejects_extra_conversion() {
    let amount = FxAmount::new(Currency::Jpy, 100);
    let error = to_yen(
        amount,
        Some(&conversion(FxRounding::Floor)),
        RecordKind::Income,
    )
    .unwrap_err();
    assert_eq!(error, SecuritiesError::RateNotAllowed);
}

#[test]
fn usd_requires_conversion() {
    let amount = FxAmount::new(Currency::Usd, 100);
    let error = to_yen(amount, None, RecordKind::Income).unwrap_err();
    assert_eq!(error, SecuritiesError::RateRequired(Currency::Usd));
}

#[test]
fn usd_converts_with_floor_and_ceil() {
    // 1 USD = 150.25 JPY、100 セント = 1 USD → 150.25 円。
    let amount = FxAmount::new(Currency::Usd, 100);
    assert_eq!(
        to_yen(
            amount,
            Some(&conversion(FxRounding::Floor)),
            RecordKind::Income
        )
        .unwrap(),
        Yen::new(150)
    );
    assert_eq!(
        to_yen(
            amount,
            Some(&conversion(FxRounding::Ceil)),
            RecordKind::Income
        )
        .unwrap(),
        Yen::new(151)
    );
}

#[test]
fn usd_exact_conversion_has_no_rounding_difference() {
    // 1 USD = 150.00 JPY。
    let exact = FxConversion {
        numerator: 150,
        denominator: 1,
        ..conversion(FxRounding::Floor)
    };
    let amount = FxAmount::new(Currency::Usd, 1_000);
    assert_eq!(
        to_yen(amount, Some(&exact), RecordKind::Income).unwrap(),
        Yen::new(1_500)
    );
    assert_eq!(
        to_yen(
            amount,
            Some(&FxConversion {
                rounding: FxRounding::Ceil,
                ..exact
            }),
            RecordKind::Income
        )
        .unwrap(),
        Yen::new(1_500)
    );
}

#[test]
fn usd_zero_converts_to_zero() {
    let amount = FxAmount::new(Currency::Usd, 0);
    assert_eq!(
        to_yen(
            amount,
            Some(&conversion(FxRounding::Ceil)),
            RecordKind::Income
        )
        .unwrap(),
        Yen::ZERO
    );
}

#[test]
fn non_ttm_kind_is_rejected() {
    let tts = FxConversion {
        kind: RateKind::Tts,
        ..conversion(FxRounding::Floor)
    };
    let error = tts.validate().unwrap_err();
    assert!(matches!(error, SecuritiesError::UnsupportedRateKind("tts")));
}

#[test]
fn allowed_rate_kinds_depend_on_record_kind() {
    use RateKind::{Ttb, Ttm, Tts};
    assert_eq!(allowed_rate_kinds(RecordKind::Buy), &[Tts]);
    assert_eq!(allowed_rate_kinds(RecordKind::RsuCost), &[Tts]);
    assert_eq!(allowed_rate_kinds(RecordKind::Sell), &[Ttb]);
    assert_eq!(allowed_rate_kinds(RecordKind::Redemption), &[Ttb]);
    assert_eq!(allowed_rate_kinds(RecordKind::Income), &[Ttm]);
    assert_eq!(allowed_rate_kinds(RecordKind::RsuSalary), &[Ttm]);
}

#[test]
fn validate_for_accepts_only_allowed_kinds() {
    let tts = FxConversion {
        kind: RateKind::Tts,
        ..conversion(FxRounding::Floor)
    };
    assert!(tts.validate_for(RecordKind::Buy).is_ok());
    assert!(tts.validate_for(RecordKind::RsuCost).is_ok());
    let error = tts.validate_for(RecordKind::Sell).unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::RateKindNotAllowed {
            record: "sell",
            kind: "tts",
        }
    );
    let ttm = conversion(FxRounding::Floor);
    let error = ttm.validate_for(RecordKind::Buy).unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::RateKindNotAllowed {
            record: "buy",
            kind: "ttm",
        }
    );
}

#[test]
fn to_yen_uses_record_kind() {
    let tts = FxConversion {
        kind: RateKind::Tts,
        ..conversion(FxRounding::Floor)
    };
    let amount = FxAmount::new(Currency::Usd, 100);
    assert_eq!(
        to_yen(amount, Some(&tts), RecordKind::Buy).unwrap(),
        Yen::new(150)
    );
    assert_eq!(
        to_yen(amount, Some(&tts), RecordKind::Sell).unwrap_err(),
        SecuritiesError::RateKindNotAllowed {
            record: "sell",
            kind: "tts",
        }
    );
}

#[test]
fn invalid_source_is_rejected() {
    for source in ["", "MUFG", "a b", &"a".repeat(33), "-mufg"] {
        let bad = FxConversion {
            source: source.to_owned(),
            ..conversion(FxRounding::Floor)
        };
        assert!(
            matches!(bad.validate(), Err(SecuritiesError::InvalidRateSource(_))),
            "source={source:?}"
        );
    }
}

#[test]
fn non_positive_ratio_is_rejected() {
    let zero = FxConversion {
        numerator: 0,
        ..conversion(FxRounding::Floor)
    };
    assert!(matches!(
        zero.validate(),
        Err(SecuritiesError::Kernel(
            crate::KernelError::InvalidRate { .. }
        ))
    ));
    let den = FxConversion {
        denominator: 0,
        ..conversion(FxRounding::Floor)
    };
    assert!(matches!(
        den.validate(),
        Err(SecuritiesError::Kernel(
            crate::KernelError::InvalidRate { .. }
        ))
    ));
}

#[test]
fn from_selection_uses_used_date_after_fallback() {
    let rate = crate::FxRate::new(NewFxRate {
        rate_date: date("2026-12-23"),
        base: Currency::Usd,
        quote: Currency::Jpy,
        kind: RateKind::Ttm,
        numerator: 16_000,
        denominator: 100,
        source: "mufg".to_owned(),
        origin: RateOrigin::BankPublic,
        acquired_on: date("2026-12-25"),
        verified_on: None,
    })
    .unwrap();
    let selection = select_rate(
        &[rate],
        &RateRequest {
            date: date("2026-12-25"),
            kind: RateKind::Ttm,
            source: "mufg".to_owned(),
        },
    )
    .unwrap();
    assert!(selection.shifted);
    let fx = FxConversion::from_selection(&selection, FxRounding::Floor);
    assert_eq!(fx.rate_date, date("2026-12-23"));
    assert_eq!(fx.kind, RateKind::Ttm);
    assert_eq!(fx.source, "mufg");
    assert_eq!(fx.numerator, 16_000);
    assert_eq!(fx.denominator, 100);
    assert_eq!(fx.rounding, FxRounding::Floor);
}
