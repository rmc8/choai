use super::*;

fn input(source: &str) -> NewFxRate {
    NewFxRate {
        rate_date: IsoDate::new("2026-12-24").unwrap(),
        base: Currency::Usd,
        quote: Currency::Jpy,
        kind: RateKind::Ttm,
        numerator: 16_187,
        denominator: 100,
        source: source.to_owned(),
        origin: RateOrigin::BankPublic,
        acquired_on: IsoDate::new("2026-12-24").unwrap(),
        verified_on: None,
    }
}

#[test]
fn constructs_usd_jpy_rate() {
    let rate = FxRate::new(input("mufg")).unwrap();
    assert_eq!(rate.numerator, 16_187);
    assert_eq!(rate.denominator, 100);
    assert_eq!(rate.kind, RateKind::Ttm);
}

#[test]
fn rejects_unsupported_pairs() {
    let mut jpy_usd = input("mufg");
    jpy_usd.base = Currency::Jpy;
    jpy_usd.quote = Currency::Usd;
    assert!(matches!(
        FxRate::new(jpy_usd).unwrap_err(),
        FxError::UnsupportedPair { .. }
    ));

    let mut usd_usd = input("mufg");
    usd_usd.quote = Currency::Usd;
    assert!(matches!(
        FxRate::new(usd_usd).unwrap_err(),
        FxError::UnsupportedPair { .. }
    ));
}

#[test]
fn rejects_non_positive_numbers() {
    let mut zero = input("mufg");
    zero.numerator = 0;
    assert!(matches!(
        FxRate::new(zero).unwrap_err(),
        FxError::Kernel(crate::KernelError::InvalidRate { .. })
    ));

    let mut negative = input("mufg");
    negative.denominator = -100;
    assert!(matches!(
        FxRate::new(negative).unwrap_err(),
        FxError::Kernel(crate::KernelError::InvalidRate { .. })
    ));
}

#[test]
fn validates_source_format() {
    for valid in ["mufg", "mizuho", "a", "a0_-9", "manual-csv"] {
        assert!(FxRate::new(input(valid)).is_ok());
    }
    let too_long = "a".repeat(33);
    let empty = "";
    for invalid in [empty, "MUFG", "mufg bank", "mufg.csv", "-x", &too_long] {
        assert!(matches!(
            FxRate::new(input(invalid)).unwrap_err(),
            FxError::InvalidSource(_)
        ));
    }
}

#[test]
fn converts_with_floor_and_ceil() {
    let rate = FxRate::new(input("mufg")).unwrap();
    let one_twenty_three = FxAmount::new(Currency::Usd, 123); // $1.23
    assert_eq!(
        rate.convert(one_twenty_three, FxRounding::Floor).unwrap(),
        Yen::new(199)
    );
    assert_eq!(
        rate.convert(one_twenty_three, FxRounding::Ceil).unwrap(),
        Yen::new(200)
    );
    let hundred = FxAmount::new(Currency::Usd, 10_000); // $100.00
    assert_eq!(
        rate.convert(hundred, FxRounding::Floor).unwrap(),
        Yen::new(16_187)
    );
}

#[test]
fn converts_negative_amount_by_kernel_semantics() {
    let rate = FxRate::new(input("mufg")).unwrap();
    let negative = FxAmount::new(Currency::Usd, -123);
    assert_eq!(
        rate.convert(negative, FxRounding::Floor).unwrap(),
        Yen::new(-200)
    );
    assert_eq!(
        rate.convert(negative, FxRounding::Ceil).unwrap(),
        Yen::new(-199)
    );
}

#[test]
fn rejects_jpy_amount_for_usd_rate() {
    let rate = FxRate::new(input("mufg")).unwrap();
    let jpy = FxAmount::new(Currency::Jpy, 100);
    assert!(matches!(
        rate.convert(jpy, FxRounding::Floor).unwrap_err(),
        FxError::Kernel(crate::KernelError::CurrencyMismatch { .. })
    ));
}

#[test]
fn kind_and_origin_string_roundtrip() {
    for kind in [RateKind::Ttm, RateKind::Tts, RateKind::Ttb] {
        assert_eq!(RateKind::parse(kind.as_str()), Some(kind));
    }
    for origin in [
        RateOrigin::BankPublic,
        RateOrigin::Official,
        RateOrigin::Manual,
        RateOrigin::Csv,
    ] {
        assert_eq!(RateOrigin::parse(origin.as_str()), Some(origin));
    }
    assert_eq!(RateKind::parse("TTM"), None);
    assert_eq!(RateOrigin::parse("unknown"), None);
}

#[test]
fn serde_roundtrip() {
    let rate = FxRate::new(input("mufg")).unwrap();
    let json = serde_json::to_string(&rate).unwrap();
    let back: FxRate = serde_json::from_str(&json).unwrap();
    assert_eq!(back, rate);
    assert!(json.contains("\"kind\":\"ttm\""));
    assert!(json.contains("\"origin\":\"bank_public\""));
    assert!(json.contains("\"rate_date\":\"2026-12-24\""));
}
