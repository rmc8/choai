use serde::{Deserialize, Serialize};

use crate::fx::FxError;
use crate::{Currency, ExchangeRate, FxAmount, IsoDate, Yen};

/// レート種別。`JSON` / DB では `"ttm"` / `"tts"` / `"ttb"`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RateKind {
    /// 対顧客直物電信売買相場の仲値。
    Ttm,
    /// 対顧客直物電信売相場。
    Tts,
    /// 対顧客直物電信買相場。
    Ttb,
}

impl RateKind {
    /// DB / `CSV` 用の小文字表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ttm => "ttm",
            Self::Tts => "tts",
            Self::Ttb => "ttb",
        }
    }

    /// 小文字表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "ttm" => Some(Self::Ttm),
            "tts" => Some(Self::Tts),
            "ttb" => Some(Self::Ttb),
            _ => None,
        }
    }
}

/// 取得の性格。`JSON` / DB では `"bank_public"` / `"official"` / `"manual"` / `"csv"`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RateOrigin {
    /// 金融機関の公表相場。
    BankPublic,
    /// 公式資料。
    Official,
    /// 手入力。
    Manual,
    /// `CSV` 取込。
    Csv,
}

impl RateOrigin {
    /// DB / `CSV` 用の小文字表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BankPublic => "bank_public",
            Self::Official => "official",
            Self::Manual => "manual",
            Self::Csv => "csv",
        }
    }

    /// 小文字表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "bank_public" => Some(Self::BankPublic),
            "official" => Some(Self::Official),
            "manual" => Some(Self::Manual),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }
}

/// 円換算の端数方向。どちらを使うかは呼び出し側（`tax-calc` / `securities`）が明示する。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FxRounding {
    /// 1 円未満切り捨て（−∞ 方向）。
    Floor,
    /// 1 円未満切り上げ（+∞ 方向）。
    Ceil,
}

/// 検証前のレート入力。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFxRate {
    /// レートの適用日（新規分野の対顧客相場の公表日）。
    pub rate_date: IsoDate,
    /// レートの基準通貨（V1 は USD）。
    pub base: Currency,
    /// レートの表示通貨（V1 は JPY）。
    pub quote: Currency,
    /// レート種別。
    pub kind: RateKind,
    /// レートの分子（正）。
    pub numerator: i64,
    /// レートの分母（正）。
    pub denominator: i64,
    /// 出所の識別子（`^[a-z0-9][a-z0-9_-]{0,31}$`）。
    pub source: String,
    /// 取得の性格。
    pub origin: RateOrigin,
    /// 取得日。
    pub acquired_on: IsoDate,
    /// 確認日（任意）。
    pub verified_on: Option<IsoDate>,
}

/// 検証済みのレート 1 件。1 USD = `numerator / denominator` JPY。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FxRate {
    /// レートの適用日。
    pub rate_date: IsoDate,
    /// 基準通貨（V1 は USD）。
    pub base: Currency,
    /// 表示通貨（V1 は JPY）。
    pub quote: Currency,
    /// レート種別。
    pub kind: RateKind,
    /// 分子（正）。
    pub numerator: i64,
    /// 分母（正）。
    pub denominator: i64,
    /// 出所の識別子。
    pub source: String,
    /// 取得の性格。
    pub origin: RateOrigin,
    /// 取得日。
    pub acquired_on: IsoDate,
    /// 確認日。
    pub verified_on: Option<IsoDate>,
}

impl FxRate {
    /// 入力を検証してレートを作る。不変条件を壊す構築を防ぐ。
    ///
    /// # Errors
    ///
    /// - USD/JPY 以外の通貨ペアは [`FxError::UnsupportedPair`]
    /// - 分子・分母が正でないときは [`FxError::Kernel`]（[`crate::KernelError::InvalidRate`]）
    /// - 出所の識別子が規則に合わないときは [`FxError::InvalidSource`]
    pub fn new(input: NewFxRate) -> Result<Self, FxError> {
        if input.base != Currency::Usd || input.quote != Currency::Jpy {
            return Err(FxError::UnsupportedPair {
                base: input.base,
                quote: input.quote,
            });
        }
        // 分子・分母の検査は kernel の検証に任せる。
        ExchangeRate::new(input.base, input.quote, input.numerator, input.denominator)?;
        validate_source(&input.source)?;
        Ok(Self {
            rate_date: input.rate_date,
            base: input.base,
            quote: input.quote,
            kind: input.kind,
            numerator: input.numerator,
            denominator: input.denominator,
            source: input.source,
            origin: input.origin,
            acquired_on: input.acquired_on,
            verified_on: input.verified_on,
        })
    }

    /// `kernel` の [`ExchangeRate`] に変換する。
    ///
    /// # Errors
    ///
    /// 構築後に不変条件が壊れていた場合のみ（通常は [`FxError::Kernel`]）。
    pub fn exchange_rate(&self) -> Result<ExchangeRate, FxError> {
        Ok(ExchangeRate::new(
            self.base,
            self.quote,
            self.numerator,
            self.denominator,
        )?)
    }

    /// USD 建ての `amount` を円に換算する。端数は `rounding` に従う。
    ///
    /// # Errors
    ///
    /// - `amount` の通貨が USD でないときは [`FxError::Kernel`]（`CurrencyMismatch`）
    /// - 換算結果が `i64` の範囲を超えたときは [`FxError::Kernel`]（`Overflow`）
    pub fn convert(&self, amount: FxAmount, rounding: FxRounding) -> Result<Yen, FxError> {
        let rate = self.exchange_rate()?;
        let converted = match rounding {
            FxRounding::Floor => rate.convert_floor(amount)?,
            FxRounding::Ceil => rate.convert_ceil(amount)?,
        };
        Ok(converted.as_yen()?)
    }
}

fn validate_source(source: &str) -> Result<(), FxError> {
    let bytes = source.as_bytes();
    let Some(&first) = bytes.first() else {
        return Err(FxError::InvalidSource(source.to_owned()));
    };
    let valid_first = first.is_ascii_lowercase() || first.is_ascii_digit();
    let valid_rest = bytes[1..].iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_' || *byte == b'-'
    });
    if !valid_first || !valid_rest || bytes.len() > 32 {
        return Err(FxError::InvalidSource(source.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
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
}
