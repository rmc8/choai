//! 為替レート API のリクエスト・レスポンス DTO。

use choai_core::{
    Currency, FxAmount, FxRate, FxRounding, IsoDate, NewFxRate, RateKind, RateOrigin, RateRequest,
    RateSelection,
};
use choai_store::fx::{ImportMeta, ImportSummary};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;

fn parse_date(value: &str, field: &str) -> Result<IsoDate, ApiError> {
    IsoDate::new(value).map_err(|err| ApiError::BadRequest(format!("{field} が不正です: {err}")))
}

fn parse_currency(value: &str, field: &str) -> Result<Currency, ApiError> {
    Currency::parse_code(value)
        .ok_or_else(|| ApiError::BadRequest(format!("{field} が不正です: {value}")))
}

/// レート登録のリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewFxRateDto {
    /// 適用日（`YYYY-MM-DD`）。
    pub rate_date: String,
    /// 基準通貨（`"USD"`）。
    pub base: String,
    /// 表示通貨（`"JPY"`）。
    pub quote: String,
    /// レート種別（`"ttm"` / `"tts"` / `"ttb"`）。
    pub kind: String,
    /// 分子。
    pub numerator: i64,
    /// 分母。
    pub denominator: i64,
    /// 出所の識別子。
    pub source: String,
    /// 取得の性格（`"bank_public"` / `"official"` / `"manual"` / `"csv"`）。
    pub origin: String,
    /// 取得日（`YYYY-MM-DD`）。
    pub acquired_on: String,
    /// 確認日（任意、`YYYY-MM-DD`）。
    #[serde(default)]
    pub verified_on: Option<String>,
}

impl NewFxRateDto {
    /// ドメインの入力に変換する。
    ///
    /// # Errors
    ///
    /// 日付・通貨・列挙が不正なとき 400。
    pub fn into_core(self) -> Result<NewFxRate, ApiError> {
        let kind = RateKind::parse(&self.kind)
            .ok_or_else(|| ApiError::BadRequest(format!("kind が不正です: {}", self.kind)))?;
        let origin = RateOrigin::parse(&self.origin)
            .ok_or_else(|| ApiError::BadRequest(format!("origin が不正です: {}", self.origin)))?;
        let verified_on = self
            .verified_on
            .map(|value| parse_date(&value, "verified_on"))
            .transpose()?;
        Ok(NewFxRate {
            rate_date: parse_date(&self.rate_date, "rate_date")?,
            base: parse_currency(&self.base, "base")?,
            quote: parse_currency(&self.quote, "quote")?,
            kind,
            numerator: self.numerator,
            denominator: self.denominator,
            source: self.source,
            origin,
            acquired_on: parse_date(&self.acquired_on, "acquired_on")?,
            verified_on,
        })
    }
}

/// レート参照のクエリ。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FxLookupQuery {
    /// 要求日（`YYYY-MM-DD`）。
    pub date: String,
    /// レート種別（`"ttm"` / `"tts"` / `"ttb"`）。
    pub kind: String,
    /// 出所の識別子。
    pub source: String,
}

impl FxLookupQuery {
    /// コアの参照要求に変換する。
    ///
    /// # Errors
    ///
    /// 日付・種別が不正、または `source` が空のとき 400。
    pub fn into_core(self) -> Result<RateRequest, ApiError> {
        build_rate_request(&self.date, &self.kind, &self.source)
    }
}

pub(crate) fn build_rate_request(
    date: &str,
    kind: &str,
    source: &str,
) -> Result<RateRequest, ApiError> {
    let date = parse_date(date, "date")?;
    let kind = RateKind::parse(kind)
        .ok_or_else(|| ApiError::BadRequest(format!("kind が不正です: {kind}")))?;
    if source.trim().is_empty() {
        return Err(ApiError::BadRequest("source が空です".to_owned()));
    }
    Ok(RateRequest {
        date,
        kind,
        source: source.to_owned(),
    })
}

/// 円換算のリクエスト（USD → JPY）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConvertFxRequest {
    /// USD の最小通貨単位（セント）。
    pub amount_minor: i64,
    /// 通貨（V1 は `"USD"` のみ）。
    pub currency: String,
    /// 要求日（`YYYY-MM-DD`）。
    pub date: String,
    /// レート種別（`"ttm"` / `"tts"` / `"ttb"`）。
    pub kind: String,
    /// 出所の識別子。
    pub source: String,
    /// 1 円未満の端数方向（`"floor"` / `"ceil"`）。
    pub rounding: String,
}

/// 検証済みの円換算入力。
#[derive(Debug)]
pub struct ConvertFxCore {
    /// レート参照の要求。
    pub request: RateRequest,
    /// 換算する外貨金額。
    pub amount: FxAmount,
    /// 端数方向。
    pub rounding: FxRounding,
}

impl ConvertFxRequest {
    /// コアの入力に変換する。
    ///
    /// # Errors
    ///
    /// 通貨が `"USD"` でない、端数方向・日付・種別が不正、`source` が空のとき 400。
    pub fn into_core(self) -> Result<ConvertFxCore, ApiError> {
        if self.currency != "USD" {
            return Err(ApiError::BadRequest(format!(
                "currency は \"USD\" のみ対応です: {}",
                self.currency
            )));
        }
        let rounding = match self.rounding.as_str() {
            "floor" => FxRounding::Floor,
            "ceil" => FxRounding::Ceil,
            other => {
                return Err(ApiError::BadRequest(format!(
                    "rounding が不正です: {other}"
                )));
            }
        };
        let request = build_rate_request(&self.date, &self.kind, &self.source)?;
        Ok(ConvertFxCore {
            request,
            amount: FxAmount::new(Currency::Usd, self.amount_minor),
            rounding,
        })
    }
}

/// レート参照の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RateLookupDto {
    /// 選んだレート。
    pub rate: FxRate,
    /// 要求日。
    pub requested_date: String,
    /// 実際に使ったレートの適用日。
    pub used_date: String,
    /// 要求日と適用日が異なるか。
    pub shifted: bool,
}

impl RateLookupDto {
    /// 選択結果から作る。
    #[must_use]
    pub fn from_selection(selection: &RateSelection) -> Self {
        Self {
            rate: selection.rate.clone(),
            requested_date: selection.requested_date.as_str().to_owned(),
            used_date: selection.used_date.as_str().to_owned(),
            shifted: selection.shifted,
        }
    }
}

/// 円換算の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ConvertFxResultDto {
    /// 使ったレートの参照結果。
    pub lookup: RateLookupDto,
    /// 円換算額（円）。
    pub yen: i64,
}

fn default_csv_origin() -> String {
    "csv".to_owned()
}

/// 正規化為替レート CSV 取込のリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportFxRatesCsvRequest {
    /// 正規化 CSV 本文（`date,base,quote,kind,numerator,denominator`）。
    pub csv: String,
    /// 出所の識別子（`^[a-z0-9][a-z0-9_-]{0,31}$`）。
    pub source: String,
    /// 取得の性格（既定 `"csv"`）。
    #[serde(default = "default_csv_origin")]
    pub origin: String,
    /// 取得日（`YYYY-MM-DD`）。
    pub acquired_on: String,
    /// 確認日（任意、`YYYY-MM-DD`）。
    #[serde(default)]
    pub verified_on: Option<String>,
}

impl ImportFxRatesCsvRequest {
    /// CSV 本文と検証済みメタデータに変換する。
    ///
    /// # Errors
    ///
    /// `origin`・`acquired_on`・`verified_on` が不正なとき 400。
    pub fn into_parts(self) -> Result<(String, ImportMeta), ApiError> {
        let origin = RateOrigin::parse(&self.origin)
            .ok_or_else(|| ApiError::BadRequest(format!("origin が不正です: {}", self.origin)))?;
        let acquired_on = parse_date(&self.acquired_on, "acquired_on")?;
        let verified_on = self
            .verified_on
            .map(|value| parse_date(&value, "verified_on"))
            .transpose()?;
        Ok((
            self.csv,
            ImportMeta {
                source: self.source,
                origin,
                acquired_on,
                verified_on,
            },
        ))
    }
}

/// 正規化為替レート CSV 取込の結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FxImportSummaryDto {
    /// 新規に挿入した行数。
    pub inserted: usize,
    /// 既存と同一内容でスキップした行数。
    pub unchanged: usize,
}

impl From<ImportSummary> for FxImportSummaryDto {
    fn from(value: ImportSummary) -> Self {
        Self {
            inserted: value.inserted,
            unchanged: value.unchanged,
        }
    }
}
