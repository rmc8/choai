use serde::{Deserialize, Serialize};

use crate::{FxAmount, IsoDate, Yen};

use super::SecuritiesError;
use super::fx::{FxConversion, to_yen};
use super::transaction::{check_memo, ensure_currency};
use super::types::SecuritiesInstrument;

/// RSU 受給の入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewRsuVest {
    /// 口座 ID（株式の預け入れ先）。
    pub account_id: i64,
    /// 銘柄 ID（上場株式等のみ）。
    pub instrument_id: i64,
    /// 権利確定日（給与所得の計上日。円換算日の確定は第 2 ゲート）。
    pub vested_on: IsoDate,
    /// 株数（`> 0`）。
    pub shares: i64,
    /// 権利確定日の 1 株当たり時価（元通貨の最小単位）。任意。
    pub fair_value: Option<FxAmount>,
    /// 時価総額（給与所得に算入する元通貨額。`> 0`）。
    pub gross_amount: FxAmount,
    /// 円換算のスナップショット（USD のとき必須、JPY のとき `None`）。
    pub fx: Option<FxConversion>,
    /// メモ（任意、256 文字以内）。
    pub memo: Option<String>,
}

/// 検証済みの RSU 受給。円換算額は作成時に計算して固定する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RsuVest {
    /// RSU 受給 ID。
    pub id: i64,
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 権利確定日。
    pub vested_on: IsoDate,
    /// 株数。
    pub shares: i64,
    /// 権利確定日の 1 株当たり時価。任意。
    pub fair_value: Option<FxAmount>,
    /// 時価総額（元通貨）。
    pub gross_amount: FxAmount,
    /// 円換算のスナップショット。
    pub fx: Option<FxConversion>,
    /// 円換算した時価総額（給与所得に算入する額）。
    pub yen_amount: Yen,
    /// メモ。
    pub memo: Option<String>,
}

impl RsuVest {
    /// 検証し、円換算額（`yen_amount`）を計算した RSU 受給を作る。
    ///
    /// `gross_amount` と `shares × fair_value` の一致は要求しない（端数株・現金精算・
    /// 報告書の丸めがあるため）。`gross_amount` を給与所得に算入する額の正とする。
    ///
    /// # Errors
    ///
    /// 銘柄区分が上場株式等でない、通貨不一致、株数 `<= 0`、時価総額 `<= 0`、
    /// 時価の負値、メモ長超過、レートの欠落・余分・不正。
    pub fn new(
        id: i64,
        input: NewRsuVest,
        instrument: &SecuritiesInstrument,
    ) -> Result<Self, SecuritiesError> {
        let draft = Self {
            id,
            account_id: input.account_id,
            instrument_id: input.instrument_id,
            vested_on: input.vested_on,
            shares: input.shares,
            fair_value: input.fair_value,
            gross_amount: input.gross_amount,
            fx: input.fx,
            yen_amount: Yen::ZERO,
            memo: input.memo,
        };
        let yen_amount = check_rsu(&draft, instrument)?;
        Ok(Self {
            yen_amount,
            ..draft
        })
    }
}

/// RSU 受給の制約を検証し、円換算額を再計算する。
///
/// `new` と `verify_securities_records` が共有する。
pub(crate) fn check_rsu(
    vest: &RsuVest,
    instrument: &SecuritiesInstrument,
) -> Result<Yen, SecuritiesError> {
    if !instrument.kind.allows_rsu() {
        return Err(SecuritiesError::RsuInstrumentNotAllowed(
            instrument.kind.as_str(),
        ));
    }
    ensure_currency(vest.gross_amount.currency(), instrument.currency)?;
    if let Some(fair_value) = vest.fair_value {
        ensure_currency(fair_value.currency(), instrument.currency)?;
        if fair_value.minor_units() < 0 {
            return Err(SecuritiesError::NegativeAmount {
                field: "fair_value",
                value: fair_value.minor_units(),
            });
        }
    }
    if vest.shares <= 0 {
        return Err(SecuritiesError::InvalidQuantity(vest.shares));
    }
    if vest.gross_amount.minor_units() <= 0 {
        return Err(SecuritiesError::NonPositiveAmount {
            field: "gross_amount",
            value: vest.gross_amount.minor_units(),
        });
    }
    check_memo(vest.memo.as_deref())?;
    to_yen(vest.gross_amount, vest.fx.as_ref())
}

#[cfg(test)]
mod tests {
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

    fn usd_input() -> NewRsuVest {
        NewRsuVest {
            account_id: 1,
            instrument_id: 10,
            vested_on: date("2026-12-23"),
            shares: 10,
            fair_value: Some(FxAmount::new(Currency::Usd, 12_000)),
            gross_amount: FxAmount::new(Currency::Usd, 120_000),
            fx: Some(fx()),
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
        // 1,200.00 USD × 150.25 = 180,300 円。
        assert_eq!(vest.yen_amount, Yen::new(180_300));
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
    }

    #[test]
    fn rejects_non_equity_instrument() {
        for kind in [InstrumentKind::MutualFund, InstrumentKind::Mmf] {
            let mut input = usd_input();
            input.fx = None;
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
            memo: None,
        };
        let vest = RsuVest::new(
            1,
            input,
            &instrument(InstrumentKind::ListedStock, Currency::Jpy),
        )
        .unwrap();
        assert_eq!(vest.yen_amount, Yen::new(250_000));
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
}
