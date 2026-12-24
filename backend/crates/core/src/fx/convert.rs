use crate::fx::{FxError, FxRate, FxRounding, NewFxRate, RateKind};
use crate::{FxAmount, KernelError, Yen};

/// USD 建ての `amount` を円に換算する。端数は `rounding` に従う。
///
/// どちらの端数方向・レート種別（TTM / TTS / TTB）を使うかは
/// `tax-calc` / `securities` の年分ルールが決める。
///
/// # Errors
///
/// - `amount` の通貨が USD でないときは [`FxError::Kernel`]（`CurrencyMismatch`）
/// - 換算結果が `i64` の範囲を超えたときは [`FxError::Kernel`]（`Overflow`）
pub fn convert_to_jpy(
    rate: &FxRate,
    amount: FxAmount,
    rounding: FxRounding,
) -> Result<Yen, FxError> {
    rate.convert(amount, rounding)
}

/// TTS と TTB から TTM を正確な有理数で導出する。
///
/// `TTM = (TTS + TTB) / 2` を約分し、`i64` の分子・分母に収める。
/// 金融機関が TTM を公開している場合は、そちらを取り込むことを優先する。
///
/// # Errors
///
/// - 引数の `kind` が TTS / TTB でない、またはメタデータ（日付・通貨・出所・取得日等）が
///   一致しないときは [`FxError::MismatchedMetadata`]
/// - 計算結果が `i64` の範囲を超えたときは [`FxError::Kernel`]（`Overflow`）
pub fn ttm_from_tts_ttb(tts: &FxRate, ttb: &FxRate) -> Result<FxRate, FxError> {
    if tts.kind != RateKind::Tts {
        return Err(FxError::MismatchedMetadata(
            "第 1 引数の kind が Tts ではありません".to_owned(),
        ));
    }
    if ttb.kind != RateKind::Ttb {
        return Err(FxError::MismatchedMetadata(
            "第 2 引数の kind が Ttb ではありません".to_owned(),
        ));
    }
    if tts.rate_date != ttb.rate_date
        || tts.base != ttb.base
        || tts.quote != ttb.quote
        || tts.source != ttb.source
        || tts.origin != ttb.origin
        || tts.acquired_on != ttb.acquired_on
        || tts.verified_on != ttb.verified_on
    {
        return Err(FxError::MismatchedMetadata(
            "TTS と TTB のメタデータが一致しません".to_owned(),
        ));
    }

    let sell_num = i128::from(tts.numerator);
    let sell_den = i128::from(tts.denominator);
    let buy_num = i128::from(ttb.numerator);
    let buy_den = i128::from(ttb.denominator);

    let numerator = sell_num
        .checked_mul(buy_den)
        .and_then(|left| {
            buy_num
                .checked_mul(sell_den)
                .and_then(|right| left.checked_add(right))
        })
        .ok_or(KernelError::Overflow)?;
    let denominator = sell_den
        .checked_mul(buy_den)
        .and_then(|product| product.checked_mul(2))
        .ok_or(KernelError::Overflow)?;

    let divisor = gcd(numerator, denominator);
    let numerator = i64::try_from(numerator / divisor).map_err(|_| KernelError::Overflow)?;
    let denominator = i64::try_from(denominator / divisor).map_err(|_| KernelError::Overflow)?;

    FxRate::new(NewFxRate {
        rate_date: tts.rate_date.clone(),
        base: tts.base,
        quote: tts.quote,
        kind: RateKind::Ttm,
        numerator,
        denominator,
        source: tts.source.clone(),
        origin: tts.origin,
        acquired_on: tts.acquired_on.clone(),
        verified_on: tts.verified_on.clone(),
    })
}

fn gcd(mut left: i128, mut right: i128) -> i128 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IsoDate;
    use crate::fx::RateOrigin;

    fn date(value: &str) -> IsoDate {
        IsoDate::new(value).unwrap()
    }

    fn leg(kind: RateKind, numerator: i64, denominator: i64, source: &str) -> FxRate {
        FxRate::new(NewFxRate {
            rate_date: date("2026-12-24"),
            base: Currency::Usd,
            quote: Currency::Jpy,
            kind,
            numerator,
            denominator,
            source: source.to_owned(),
            origin: RateOrigin::BankPublic,
            acquired_on: date("2026-12-24"),
            verified_on: None,
        })
        .unwrap()
    }

    use crate::Currency;

    #[test]
    fn averages_tts_and_ttb() {
        let tts = leg(RateKind::Tts, 16_287, 100, "mufg");
        let ttb = leg(RateKind::Ttb, 16_087, 100, "mufg");
        let ttm = ttm_from_tts_ttb(&tts, &ttb).unwrap();
        assert_eq!(ttm.kind, RateKind::Ttm);
        assert_eq!(ttm.numerator, 16_187);
        assert_eq!(ttm.denominator, 100);
    }

    #[test]
    fn produces_three_decimal_ttm_exactly() {
        let tts = leg(RateKind::Tts, 16_287, 100, "mufg");
        let ttb = leg(RateKind::Ttb, 16_086, 100, "mufg");
        let ttm = ttm_from_tts_ttb(&tts, &ttb).unwrap();
        assert_eq!(ttm.numerator, 32_373);
        assert_eq!(ttm.denominator, 200);
    }

    #[test]
    fn handles_different_denominators_and_reduces() {
        let tts = leg(RateKind::Tts, 32_574, 200, "mufg"); // 162.87
        let ttb = leg(RateKind::Ttb, 16_087, 100, "mufg"); // 160.87
        let ttm = ttm_from_tts_ttb(&tts, &ttb).unwrap();
        assert_eq!(ttm.numerator, 16_187);
        assert_eq!(ttm.denominator, 100);
    }

    #[test]
    fn rejects_wrong_kinds_and_metadata_mismatch() {
        let tts = leg(RateKind::Tts, 16_287, 100, "mufg");
        let ttb = leg(RateKind::Ttb, 16_087, 100, "mufg");
        assert!(matches!(
            ttm_from_tts_ttb(&ttb, &tts).unwrap_err(),
            FxError::MismatchedMetadata(_)
        ));

        let other_source = leg(RateKind::Ttb, 16_087, 100, "mizuho");
        assert!(matches!(
            ttm_from_tts_ttb(&tts, &other_source).unwrap_err(),
            FxError::MismatchedMetadata(_)
        ));

        let mut other_date = leg(RateKind::Ttb, 16_087, 100, "mufg");
        other_date.rate_date = date("2026-12-23");
        assert!(matches!(
            ttm_from_tts_ttb(&tts, &other_date).unwrap_err(),
            FxError::MismatchedMetadata(_)
        ));
    }

    #[test]
    fn convert_to_jpy_wraps_rate_convert() {
        let rate = leg(RateKind::Ttm, 16_187, 100, "mufg");
        let amount = FxAmount::new(Currency::Usd, 123);
        assert_eq!(
            convert_to_jpy(&rate, amount, FxRounding::Floor).unwrap(),
            Yen::new(199)
        );
        assert_eq!(
            convert_to_jpy(&rate, amount, FxRounding::Ceil).unwrap(),
            Yen::new(200)
        );
    }
}
