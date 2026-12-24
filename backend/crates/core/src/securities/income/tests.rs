use crate::Currency;
use crate::fx::{FxRounding, RateKind};
use crate::securities::types::{AccountKind, InstrumentKind, SecuritiesAccount};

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

fn instrument(kind: InstrumentKind, currency: Currency) -> SecuritiesInstrument {
    SecuritiesInstrument {
        id: 10,
        symbol: "SYM".to_owned(),
        name: "銘柄".to_owned(),
        kind,
        currency,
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

fn jpy_dividend() -> NewSecuritiesIncome {
    NewSecuritiesIncome {
        account_id: 1,
        instrument_id: 10,
        kind: IncomeKind::Dividend,
        paid_on: date("2026-12-23"),
        gross_amount: FxAmount::new(Currency::Jpy, 10_000),
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        fx: None,
        withholding_tax: Yen::new(2_031),
        memo: None,
    }
}

#[test]
fn creates_jpy_dividend() {
    let income = SecuritiesIncome::new(
        1,
        jpy_dividend(),
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        &account(AccountKind::General),
    )
    .unwrap();
    assert_eq!(income.yen_gross_amount, Yen::new(10_000));
    assert_eq!(income.yen_foreign_tax, Yen::ZERO);
    assert_eq!(income.withholding_tax, Yen::new(2_031));
}

#[test]
fn creates_usd_dividend_with_foreign_tax() {
    let input = NewSecuritiesIncome {
        account_id: 1,
        instrument_id: 10,
        kind: IncomeKind::Dividend,
        paid_on: date("2026-12-23"),
        gross_amount: FxAmount::new(Currency::Usd, 10_000),
        foreign_tax: FxAmount::new(Currency::Usd, 1_000),
        fx: Some(fx(FxRounding::Floor)),
        withholding_tax: Yen::new(2_031),
        memo: None,
    };
    let income = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
        &account(AccountKind::General),
    )
    .unwrap();
    // 100.00 USD × 150.25 = 15,025 円、10.00 USD = 1,502.5 円 → 切捨て 1,502 円。
    assert_eq!(income.yen_gross_amount, Yen::new(15_025));
    assert_eq!(income.yen_foreign_tax, Yen::new(1_502));
}

#[test]
fn income_kind_must_match_instrument() {
    let cases = [
        (InstrumentKind::ListedStock, IncomeKind::FundDistribution),
        (InstrumentKind::ListedStock, IncomeKind::Interest),
        (
            InstrumentKind::ForeignListedStock,
            IncomeKind::SpecialReturn,
        ),
        (InstrumentKind::MutualFund, IncomeKind::Dividend),
        (InstrumentKind::MutualFund, IncomeKind::Interest),
        (InstrumentKind::Mmf, IncomeKind::Dividend),
        (InstrumentKind::Mmf, IncomeKind::SpecialReturn),
    ];
    for (kind, income_kind) in cases {
        let mut input = jpy_dividend();
        input.kind = income_kind;
        let error = SecuritiesIncome::new(
            1,
            input,
            &instrument(kind, Currency::Jpy),
            &account(AccountKind::General),
        )
        .unwrap_err();
        assert!(
            matches!(error, SecuritiesError::IncomeKindNotAllowed { .. }),
            "kind={} income={}",
            kind.as_str(),
            income_kind.as_str()
        );
    }
}

#[test]
fn foreign_tax_only_for_foreign_instrument() {
    let mut input = jpy_dividend();
    input.foreign_tax = FxAmount::new(Currency::Jpy, 100);
    let error = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        &account(AccountKind::General),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SecuritiesError::ForeignTaxNotAllowed("listed_stock")
    ));
}

#[test]
fn foreign_tax_cannot_exceed_gross() {
    let input = NewSecuritiesIncome {
        account_id: 1,
        instrument_id: 10,
        kind: IncomeKind::Dividend,
        paid_on: date("2026-12-23"),
        gross_amount: FxAmount::new(Currency::Usd, 100),
        foreign_tax: FxAmount::new(Currency::Usd, 101),
        fx: Some(fx(FxRounding::Floor)),
        withholding_tax: Yen::ZERO,
        memo: None,
    };
    let error = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::ForeignListedStock, Currency::Usd),
        &account(AccountKind::General),
    )
    .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::ForeignTaxExceedsGross {
            tax: 101,
            gross: 100
        }
    );
}

#[test]
fn special_return_cannot_have_tax() {
    let mut input = jpy_dividend();
    input.kind = IncomeKind::SpecialReturn;
    input.withholding_tax = Yen::new(1);
    let error = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::MutualFund, Currency::Jpy),
        &account(AccountKind::General),
    )
    .unwrap_err();
    assert_eq!(error, SecuritiesError::SpecialReturnWithTax);

    let mut input = jpy_dividend();
    input.kind = IncomeKind::SpecialReturn;
    input.withholding_tax = Yen::ZERO;
    assert!(
        SecuritiesIncome::new(
            1,
            input,
            &instrument(InstrumentKind::MutualFund, Currency::Jpy),
            &account(AccountKind::General),
        )
        .is_ok()
    );
}

#[test]
fn nisa_rejects_withholding_but_allows_zero() {
    let mut input = jpy_dividend();
    let error = SecuritiesIncome::new(
        1,
        input.clone(),
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        &account(AccountKind::Nisa),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SecuritiesError::WithholdingNotAllowed { .. }
    ));

    input.withholding_tax = Yen::ZERO;
    input.gross_amount = FxAmount::new(Currency::Jpy, 10_000);
    assert!(
        SecuritiesIncome::new(
            1,
            input,
            &instrument(InstrumentKind::ListedStock, Currency::Jpy),
            &account(AccountKind::Nisa),
        )
        .is_ok()
    );
}

#[test]
fn rejects_zero_gross_and_negative_tax() {
    let mut input = jpy_dividend();
    input.gross_amount = FxAmount::new(Currency::Jpy, 0);
    let error = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        &account(AccountKind::General),
    )
    .unwrap_err();
    assert!(matches!(error, SecuritiesError::NonPositiveAmount { .. }));

    let mut input = jpy_dividend();
    input.withholding_tax = Yen::new(-1);
    let error = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        &account(AccountKind::General),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SecuritiesError::NegativeAmount {
            field: "withholding_tax",
            ..
        }
    ));

    let mut input = jpy_dividend();
    input.foreign_tax = FxAmount::new(Currency::Jpy, -1);
    let error = SecuritiesIncome::new(
        1,
        input,
        &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        &account(AccountKind::General),
    )
    .unwrap_err();
    assert!(matches!(
        error,
        SecuritiesError::NegativeAmount {
            field: "foreign_tax",
            ..
        }
    ));
}

#[test]
fn mmf_interest_and_mutual_fund_distribution_are_accepted() {
    let mut interest = jpy_dividend();
    interest.kind = IncomeKind::Interest;
    interest.withholding_tax = Yen::new(1_000);
    assert!(
        SecuritiesIncome::new(
            1,
            interest,
            &instrument(InstrumentKind::Mmf, Currency::Jpy),
            &account(AccountKind::SpecifiedWithholding),
        )
        .is_ok()
    );

    let mut distribution = jpy_dividend();
    distribution.kind = IncomeKind::FundDistribution;
    assert!(
        SecuritiesIncome::new(
            1,
            distribution,
            &instrument(InstrumentKind::MutualFund, Currency::Jpy),
            &account(AccountKind::General),
        )
        .is_ok()
    );
}
