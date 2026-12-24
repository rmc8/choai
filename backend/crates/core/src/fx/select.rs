use crate::IsoDate;
use crate::fx::{FxError, FxRate, RateKind};

/// レート要求。V1 は USD/JPY 固定のため通貨ペアを持たない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateRequest {
    /// 要求日。
    pub date: IsoDate,
    /// 要求するレート種別。
    pub kind: RateKind,
    /// 要求する出所の識別子。
    pub source: String,
}

/// レート選択の結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateSelection {
    /// 選択したレート。
    pub rate: FxRate,
    /// 要求した日付。
    pub requested_date: IsoDate,
    /// 実際に使ったレートの適用日。
    pub used_date: IsoDate,
    /// 要求日と適用日が異なる（休日等で直前のレートへフォールバックした）場合 `true`。
    pub shifted: bool,
}

/// 同一種別・出所の中から、要求日以前で最も近いレートを選ぶ。
///
/// 所得税基本通達 57の3-2 注3(1) に従い、要求日のレートがなければ同日前の
/// 最も近い日のレートを使う。要求日より後の日は選ばない。出所・種別をまたいだ
/// 選択もしない。
///
/// # Errors
///
/// - 同日に同じ種別・出所のレートが複数あるときは [`FxError::AmbiguousRate`]
/// - 要求日以前に該当がないときは [`FxError::RateNotFound`]
pub fn select_rate(rates: &[FxRate], request: &RateRequest) -> Result<RateSelection, FxError> {
    let mut best: Option<&FxRate> = None;
    for rate in rates {
        if rate.kind != request.kind || rate.source != request.source {
            continue;
        }
        if rate.rate_date > request.date {
            continue;
        }
        match best {
            None => best = Some(rate),
            Some(current) if rate.rate_date > current.rate_date => best = Some(rate),
            Some(current) if rate.rate_date == current.rate_date => {
                return Err(FxError::AmbiguousRate {
                    rate_date: rate.rate_date.clone(),
                    kind: rate.kind,
                    source_id: rate.source.clone(),
                });
            }
            Some(_) => {}
        }
    }
    let Some(rate) = best else {
        return Err(FxError::RateNotFound {
            requested_date: request.date.clone(),
            kind: request.kind,
            source_id: request.source.clone(),
        });
    };
    let used_date = rate.rate_date.clone();
    let shifted = used_date != request.date;
    Ok(RateSelection {
        rate: rate.clone(),
        requested_date: request.date.clone(),
        used_date,
        shifted,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fx::{FxRounding, NewFxRate, RateOrigin};
    use crate::{Currency, FxAmount};

    fn date(value: &str) -> IsoDate {
        IsoDate::new(value).unwrap()
    }

    fn rate(rate_date: &str, kind: RateKind, numerator: i64, source: &str) -> FxRate {
        FxRate::new(NewFxRate {
            rate_date: date(rate_date),
            base: Currency::Usd,
            quote: Currency::Jpy,
            kind,
            numerator,
            denominator: 100,
            source: source.to_owned(),
            origin: RateOrigin::BankPublic,
            acquired_on: date("2026-12-24"),
            verified_on: None,
        })
        .unwrap()
    }

    fn request(value: &str, kind: RateKind, source: &str) -> RateRequest {
        RateRequest {
            date: date(value),
            kind,
            source: source.to_owned(),
        }
    }

    #[test]
    fn selects_exact_date() {
        let rates = vec![rate("2026-12-23", RateKind::Ttm, 16_187, "mufg")];
        let selected = select_rate(&rates, &request("2026-12-23", RateKind::Ttm, "mufg")).unwrap();
        assert!(!selected.shifted);
        assert_eq!(selected.used_date, date("2026-12-23"));
        assert_eq!(selected.rate.numerator, 16_187);
    }

    #[test]
    fn falls_back_to_nearest_prior_date_for_holiday() {
        let rates = vec![
            rate("2026-12-24", RateKind::Ttm, 16_150, "mufg"),
            rate("2026-12-25", RateKind::Ttm, 16_187, "mufg"),
        ];
        let selected = select_rate(&rates, &request("2026-12-27", RateKind::Ttm, "mufg")).unwrap();
        assert!(selected.shifted);
        assert_eq!(selected.requested_date, date("2026-12-27"));
        assert_eq!(selected.used_date, date("2026-12-25"));
        assert_eq!(selected.rate.numerator, 16_187);
    }

    #[test]
    fn never_selects_a_future_rate() {
        let rates = vec![rate("2026-12-25", RateKind::Ttm, 16_187, "mufg")];
        let error = select_rate(&rates, &request("2026-12-24", RateKind::Ttm, "mufg")).unwrap_err();
        assert!(matches!(error, FxError::RateNotFound { .. }));
    }

    #[test]
    fn isolates_source_and_kind() {
        let rates = vec![
            rate("2026-12-24", RateKind::Ttm, 16_187, "mufg"),
            rate("2026-12-24", RateKind::Tts, 16_287, "mufg"),
            rate("2026-12-24", RateKind::Ttm, 16_100, "mizuho"),
        ];
        let mizuho = select_rate(&rates, &request("2026-12-24", RateKind::Ttm, "mizuho")).unwrap();
        assert_eq!(mizuho.rate.numerator, 16_100);

        let tts = select_rate(&rates, &request("2026-12-24", RateKind::Tts, "mufg")).unwrap();
        assert_eq!(tts.rate.numerator, 16_287);

        let missing =
            select_rate(&rates, &request("2026-12-24", RateKind::Ttb, "mufg")).unwrap_err();
        assert!(matches!(missing, FxError::RateNotFound { .. }));

        let other = select_rate(&rates, &request("2026-12-24", RateKind::Ttm, "smbc")).unwrap_err();
        assert!(matches!(other, FxError::RateNotFound { .. }));
    }

    #[test]
    fn rejects_duplicate_same_day_rates() {
        let rates = vec![
            rate("2026-12-24", RateKind::Ttm, 16_187, "mufg"),
            rate("2026-12-24", RateKind::Ttm, 16_150, "mufg"),
        ];
        let error = select_rate(&rates, &request("2026-12-24", RateKind::Ttm, "mufg")).unwrap_err();
        assert!(matches!(error, FxError::AmbiguousRate { .. }));
    }

    #[test]
    fn selected_rate_converts_amount() {
        let rates = vec![rate("2026-12-24", RateKind::Ttm, 16_187, "mufg")];
        let selected = select_rate(&rates, &request("2026-12-27", RateKind::Ttm, "mufg")).unwrap();
        let amount = FxAmount::new(Currency::Usd, 123);
        assert_eq!(
            selected.rate.convert(amount, FxRounding::Floor).unwrap(),
            crate::Yen::new(199)
        );
    }
}
