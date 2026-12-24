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
mod tests {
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
}
