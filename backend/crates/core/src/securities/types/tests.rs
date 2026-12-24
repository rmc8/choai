use super::*;

#[test]
fn account_kind_roundtrips_strings() {
    for kind in [
        AccountKind::General,
        AccountKind::SpecifiedWithholding,
        AccountKind::SpecifiedNoWithholding,
        AccountKind::Nisa,
    ] {
        assert_eq!(AccountKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(
        AccountKind::parse("specified_withholding"),
        Some(AccountKind::SpecifiedWithholding)
    );
    assert_eq!(AccountKind::parse("unknown"), None);
}

#[test]
fn account_kind_capabilities() {
    assert!(AccountKind::Nisa.is_tax_exempt());
    assert!(!AccountKind::General.is_tax_exempt());
    assert!(AccountKind::SpecifiedWithholding.withholds_on_sale());
    assert!(!AccountKind::SpecifiedNoWithholding.withholds_on_sale());
    assert!(!AccountKind::General.withholds_on_sale());
    assert!(!AccountKind::Nisa.withholds_on_sale());
}

#[test]
fn instrument_kind_roundtrips_strings() {
    for kind in [
        InstrumentKind::ListedStock,
        InstrumentKind::ForeignListedStock,
        InstrumentKind::MutualFund,
        InstrumentKind::Mmf,
    ] {
        assert_eq!(InstrumentKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(InstrumentKind::parse("unknown"), None);
}

#[test]
fn instrument_kind_foreign_and_rsu() {
    assert!(InstrumentKind::ForeignListedStock.is_foreign());
    assert!(!InstrumentKind::ListedStock.is_foreign());
    assert!(!InstrumentKind::MutualFund.is_foreign());
    assert!(!InstrumentKind::Mmf.is_foreign());
    assert!(InstrumentKind::ListedStock.allows_rsu());
    assert!(InstrumentKind::ForeignListedStock.allows_rsu());
    assert!(!InstrumentKind::MutualFund.allows_rsu());
    assert!(!InstrumentKind::Mmf.allows_rsu());
}

#[test]
fn instrument_kind_income_matrix() {
    let kinds = [
        InstrumentKind::ListedStock,
        InstrumentKind::ForeignListedStock,
        InstrumentKind::MutualFund,
        InstrumentKind::Mmf,
    ];
    let incomes = [
        IncomeKind::Dividend,
        IncomeKind::FundDistribution,
        IncomeKind::SpecialReturn,
        IncomeKind::Interest,
    ];
    for kind in kinds {
        for income in incomes {
            let expected = matches!(
                (kind, income),
                (
                    InstrumentKind::ListedStock | InstrumentKind::ForeignListedStock,
                    IncomeKind::Dividend
                ) | (
                    InstrumentKind::MutualFund,
                    IncomeKind::FundDistribution | IncomeKind::SpecialReturn
                ) | (InstrumentKind::Mmf, IncomeKind::Interest)
            );
            assert_eq!(
                kind.allows_income(income),
                expected,
                "kind={} income={}",
                kind.as_str(),
                income.as_str()
            );
        }
    }
}

#[test]
fn instrument_kind_currency_matrix() {
    assert!(InstrumentKind::ListedStock.allows_currency(Currency::Jpy));
    assert!(!InstrumentKind::ListedStock.allows_currency(Currency::Usd));
    assert!(InstrumentKind::ForeignListedStock.allows_currency(Currency::Usd));
    assert!(!InstrumentKind::ForeignListedStock.allows_currency(Currency::Jpy));
    assert!(InstrumentKind::MutualFund.allows_currency(Currency::Jpy));
    assert!(!InstrumentKind::MutualFund.allows_currency(Currency::Usd));
    assert!(InstrumentKind::Mmf.allows_currency(Currency::Jpy));
    assert!(InstrumentKind::Mmf.allows_currency(Currency::Usd));
}

#[test]
fn transaction_kind_and_income_kind_roundtrip() {
    for kind in [
        TransactionKind::Buy,
        TransactionKind::Sell,
        TransactionKind::Redemption,
    ] {
        assert_eq!(TransactionKind::parse(kind.as_str()), Some(kind));
    }
    for kind in [
        IncomeKind::Dividend,
        IncomeKind::FundDistribution,
        IncomeKind::SpecialReturn,
        IncomeKind::Interest,
    ] {
        assert_eq!(IncomeKind::parse(kind.as_str()), Some(kind));
    }
    assert_eq!(TransactionKind::parse("x"), None);
    assert_eq!(IncomeKind::parse("x"), None);
}

fn account(name: &str, broker: &str) -> NewSecuritiesAccount {
    NewSecuritiesAccount {
        name: name.to_owned(),
        broker: broker.to_owned(),
        kind: AccountKind::General,
    }
}

#[test]
fn validate_account_accepts_and_rejects() {
    assert!(validate_account(&account("特定口座", "SBI証券")).is_ok());
    assert!(matches!(
        validate_account(&account("", "SBI証券")),
        Err(SecuritiesError::InvalidAccountName(_))
    ));
    assert!(matches!(
        validate_account(&account("   ", "SBI証券")),
        Err(SecuritiesError::InvalidAccountName(_))
    ));
    assert!(matches!(
        validate_account(&account(&"a".repeat(65), "SBI証券")),
        Err(SecuritiesError::InvalidAccountName(_))
    ));
    assert!(matches!(
        validate_account(&account("特定口座", "")),
        Err(SecuritiesError::InvalidBroker(_))
    ));
    assert!(validate_account(&account(&"a".repeat(64), &"b".repeat(64))).is_ok());
}

fn instrument(symbol: &str, kind: InstrumentKind, currency: Currency) -> NewSecuritiesInstrument {
    NewSecuritiesInstrument {
        symbol: symbol.to_owned(),
        name: "テスト銘柄".to_owned(),
        kind,
        currency,
    }
}

#[test]
fn validate_instrument_accepts_and_rejects() {
    assert!(
        validate_instrument(&instrument(
            "VT",
            InstrumentKind::ForeignListedStock,
            Currency::Usd
        ))
        .is_ok()
    );
    assert!(
        validate_instrument(&instrument(
            "1234",
            InstrumentKind::ListedStock,
            Currency::Jpy
        ))
        .is_ok()
    );
    assert!(
        validate_instrument(&instrument("MUFG-MMF", InstrumentKind::Mmf, Currency::Usd)).is_ok()
    );
    assert!(matches!(
        validate_instrument(&instrument("", InstrumentKind::ListedStock, Currency::Jpy)),
        Err(SecuritiesError::InvalidSymbol(_))
    ));
    assert!(matches!(
        validate_instrument(&instrument(
            "VT X",
            InstrumentKind::ForeignListedStock,
            Currency::Usd
        )),
        Err(SecuritiesError::InvalidSymbol(_))
    ));
    assert!(matches!(
        validate_instrument(&instrument(
            &"X".repeat(33),
            InstrumentKind::ListedStock,
            Currency::Jpy
        )),
        Err(SecuritiesError::InvalidSymbol(_))
    ));
    assert!(matches!(
        validate_instrument(&instrument(
            "VT",
            InstrumentKind::ForeignListedStock,
            Currency::Jpy
        )),
        Err(SecuritiesError::UnsupportedInstrumentCurrency { .. })
    ));
    assert!(matches!(
        validate_instrument(&instrument(
            "7203",
            InstrumentKind::ListedStock,
            Currency::Usd
        )),
        Err(SecuritiesError::UnsupportedInstrumentCurrency { .. })
    ));
    let mut bad_name = instrument("7203", InstrumentKind::ListedStock, Currency::Jpy);
    bad_name.name = "   ".to_owned();
    assert!(matches!(
        validate_instrument(&bad_name),
        Err(SecuritiesError::InvalidInstrumentName(_))
    ));
}
