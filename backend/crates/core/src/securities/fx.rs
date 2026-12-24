use serde::{Deserialize, Serialize};

use crate::fx::{FxRounding, RateKind, RateSelection};
use crate::{Currency, ExchangeRate, FxAmount, IsoDate, Yen};

use super::SecuritiesError;

/// 外貨換算の対象となる記録の種別。許されるレート種別を決める。
///
/// - 売買: 買付 = TTS、売却・償還 = TTB（措通 37の10・37の11共-6）
/// - 収益（配当・分配金・利子）: TTM（所基通 57の3-2）
/// - RSU の給与算入額: TTM（所基通 57の3-2）
/// - RSU の取得費: TTS（措通 37の10・37の11共-6）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum RecordKind {
    /// 買付。
    Buy,
    /// 売却。
    Sell,
    /// 償還。
    Redemption,
    /// 収益（配当・分配金・利子）。
    Income,
    /// RSU の給与所得に算入する額。
    RsuSalary,
    /// RSU の取得費。
    RsuCost,
}

impl RecordKind {
    /// エラー・出力用の `snake_case` 表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
            Self::Redemption => "redemption",
            Self::Income => "income",
            Self::RsuSalary => "rsu_salary",
            Self::RsuCost => "rsu_cost",
        }
    }
}

/// 記録種別ごとに許されるレート種別。
#[must_use]
pub const fn allowed_rate_kinds(record: RecordKind) -> &'static [RateKind] {
    match record {
        RecordKind::Buy | RecordKind::RsuCost => &[RateKind::Tts],
        RecordKind::Sell | RecordKind::Redemption => &[RateKind::Ttb],
        RecordKind::Income | RecordKind::RsuSalary => &[RateKind::Ttm],
    }
}

/// 円換算に使ったレートと端数方向。`RateSelection`（`fx` の選択結果）から作る。
///
/// 記録に固定して保存し、`verify` が元通貨額から円換算額を再計算して一致を検査する。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FxConversion {
    /// 実際に使ったレートの日付（休日フォールバック後）。
    pub rate_date: IsoDate,
    /// レート種別（記録種別ごとに許される種別が決まる）。
    pub kind: RateKind,
    /// レートの出所（`fx_rates.source` と一致する）。
    pub source: String,
    /// 1 USD = `numerator / denominator` JPY の分子。
    pub numerator: i64,
    /// 1 USD = `numerator / denominator` JPY の分母。
    pub denominator: i64,
    /// 1 円未満の端数方向。
    pub rounding: FxRounding,
}

impl FxConversion {
    /// `fx::select_rate` の結果からスナップショットを作る。
    ///
    /// `rate_date` には `used_date`（実際に使ったレートの日付）を入れる。
    #[must_use]
    pub fn from_selection(selection: &RateSelection, rounding: FxRounding) -> Self {
        let rate = &selection.rate;
        Self {
            rate_date: selection.used_date.clone(),
            kind: rate.kind,
            source: rate.source.clone(),
            numerator: rate.numerator,
            denominator: rate.denominator,
            rounding,
        }
    }

    /// スナップショットを検証し、`ExchangeRate`（USD → JPY）を返す。
    ///
    /// TTM のみ受け付ける検証（収益・RSU 給与の既定）。記録種別を区別する場合は
    /// [`Self::validate_for`] を使う。
    ///
    /// # Errors
    ///
    /// - `kind` が `Ttm` 以外のとき [`SecuritiesError::UnsupportedRateKind`]
    /// - `source` が規則（`^[a-z0-9][a-z0-9_-]{0,31}$`）に合わないとき
    ///   [`SecuritiesError::InvalidRateSource`]
    /// - 分子・分母が正でないとき [`SecuritiesError::Kernel`]（`InvalidRate`）
    pub fn validate(&self) -> Result<ExchangeRate, SecuritiesError> {
        if self.kind != RateKind::Ttm {
            return Err(SecuritiesError::UnsupportedRateKind(self.kind.as_str()));
        }
        self.validate_rate()
    }

    /// 記録種別に許されたレート種別であることを検証し、`ExchangeRate`（USD → JPY）を返す。
    ///
    /// # Errors
    ///
    /// - `kind` が記録種別に許されないとき [`SecuritiesError::RateKindNotAllowed`]
    /// - `source` が規則（`^[a-z0-9][a-z0-9_-]{0,31}$`）に合わないとき
    ///   [`SecuritiesError::InvalidRateSource`]
    /// - 分子・分母が正でないとき [`SecuritiesError::Kernel`]（`InvalidRate`）
    pub fn validate_for(&self, record: RecordKind) -> Result<ExchangeRate, SecuritiesError> {
        if !allowed_rate_kinds(record).contains(&self.kind) {
            return Err(SecuritiesError::RateKindNotAllowed {
                record: record.as_str(),
                kind: self.kind.as_str(),
            });
        }
        self.validate_rate()
    }

    fn validate_rate(&self) -> Result<ExchangeRate, SecuritiesError> {
        if !valid_source(&self.source) {
            return Err(SecuritiesError::InvalidRateSource(self.source.clone()));
        }
        let rate = ExchangeRate::new(
            Currency::Usd,
            Currency::Jpy,
            self.numerator,
            self.denominator,
        )?;
        Ok(rate)
    }
}

/// 出所の識別子（`fx` の規則と同じ）。
fn valid_source(source: &str) -> bool {
    let bytes = source.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    let valid_first = first.is_ascii_lowercase() || first.is_ascii_digit();
    let valid_rest = bytes[1..].iter().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_' || *byte == b'-'
    });
    valid_first && valid_rest && bytes.len() <= 32
}

/// 元通貨額を円に換算する。
///
/// - JPY: 金額をそのまま円にする。`fx` は `None` でなければならない
///   （指定されていると [`SecuritiesError::RateNotAllowed`]）。
/// - USD: `fx` が必須（無いと [`SecuritiesError::RateRequired`]）。
///   `record` に許されたレート種別であることを [`FxConversion::validate_for`] で確かめ、
///   `ExchangeRate` の `convert_floor` / `convert_ceil`（`fx.rounding`）で JPY の
///   `FxAmount` に換算し、円にする。
///
/// # Errors
///
/// 上記のほか、`fx` の検証エラー（[`SecuritiesError::RateKindNotAllowed`] など）・
/// 換算のオーバーフロー（[`SecuritiesError::Kernel`]）。
pub fn to_yen(
    amount: FxAmount,
    fx: Option<&FxConversion>,
    record: RecordKind,
) -> Result<Yen, SecuritiesError> {
    match amount.currency() {
        Currency::Jpy => {
            if fx.is_some() {
                return Err(SecuritiesError::RateNotAllowed);
            }
            Ok(amount.as_yen()?)
        }
        Currency::Usd => {
            let conversion = fx.ok_or(SecuritiesError::RateRequired(Currency::Usd))?;
            let rate = conversion.validate_for(record)?;
            let converted = match conversion.rounding {
                FxRounding::Floor => rate.convert_floor(amount)?,
                FxRounding::Ceil => rate.convert_ceil(amount)?,
            };
            Ok(converted.as_yen()?)
        }
    }
}

#[cfg(test)]
mod tests;
