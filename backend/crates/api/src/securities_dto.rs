//! 証券 API のリクエスト・レスポンス DTO とドメイン型の変換。

use choai_core::securities::{
    AccountKind, AccountReporting, CarryoverLoss, DividendTaxation, DividendTaxationEntry,
    DividendTaxationMethod, FxConversion, IncomeKind, InstrumentKind, ListedSecuritiesTaxResult,
    NewRsuVest, NewSecuritiesAccount, NewSecuritiesIncome, NewSecuritiesInstrument,
    NewSecuritiesTransaction, RsuVest, SecuritiesIncome, SecuritiesTransaction, TransactionKind,
};
use choai_core::{Currency, FxAmount, IsoDate, TaxYear, Yen};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::tax_dto::SecuritiesTaxSummaryDto;

fn parse_date(value: &str, field: &str) -> Result<IsoDate, ApiError> {
    IsoDate::new(value).map_err(|err| ApiError::BadRequest(format!("{field} が不正です: {err}")))
}

fn parse_optional_date(value: Option<String>, field: &str) -> Result<Option<IsoDate>, ApiError> {
    value.map(|value| parse_date(&value, field)).transpose()
}

/// 年分を検証する（1〜9999）。
pub(crate) fn to_tax_year(year: i32, field: &str) -> Result<TaxYear, ApiError> {
    TaxYear::new(year).map_err(|err| ApiError::BadRequest(format!("{field} が不正です: {err}")))
}

/// 証券口座の作成リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSecuritiesAccountDto {
    /// 口座名（1..=64 文字）。
    pub name: String,
    /// 証券会社名（1..=64 文字）。
    pub broker: String,
    /// 口座区分。
    pub kind: AccountKind,
}

impl NewSecuritiesAccountDto {
    /// ドメインの入力に変換する。
    #[must_use]
    pub fn into_core(self) -> NewSecuritiesAccount {
        NewSecuritiesAccount {
            name: self.name,
            broker: self.broker,
            kind: self.kind,
        }
    }
}

/// 銘柄の作成リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSecuritiesInstrumentDto {
    /// 銘柄コード（1..=32 文字、空白を含まない）。
    pub symbol: String,
    /// 銘柄名（1..=128 文字）。
    pub name: String,
    /// 銘柄区分。
    pub kind: InstrumentKind,
    /// 通貨（`"JPY"` / `"USD"`）。
    pub currency: Currency,
}

impl NewSecuritiesInstrumentDto {
    /// ドメインの入力に変換する。
    #[must_use]
    pub fn into_core(self) -> NewSecuritiesInstrument {
        NewSecuritiesInstrument {
            symbol: self.symbol,
            name: self.name,
            kind: self.kind,
            currency: self.currency,
        }
    }
}

/// 証券取引の作成リクエスト。金額は銘柄の通貨の最小単位。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSecuritiesTransactionDto {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 取引区分（`"buy"` / `"sell"` / `"redemption"`）。
    pub kind: TransactionKind,
    /// 受渡日（`YYYY-MM-DD`）。
    pub trade_date: String,
    /// 株数・口数（`> 0`）。
    pub quantity: i64,
    /// 1 株・1 口当たりの単価（任意）。
    #[serde(default)]
    pub price: Option<i64>,
    /// 元通貨額（`> 0`）。
    pub gross_amount: i64,
    /// 手数料（既定 0）。
    #[serde(default)]
    pub fee: i64,
    /// 約定日（外貨は必須、`YYYY-MM-DD`）。
    #[serde(default)]
    pub contract_date: Option<String>,
    /// 円換算のスナップショット（外貨は必須）。
    #[serde(default)]
    pub fx: Option<FxConversion>,
    /// 源泉徴収税額（円、既定 0）。
    #[serde(default)]
    pub withholding_tax: i64,
    /// メモ（任意、256 文字以内）。
    #[serde(default)]
    pub memo: Option<String>,
}

impl NewSecuritiesTransactionDto {
    /// 銘柄の通貨でドメインの入力に変換する。
    ///
    /// # Errors
    ///
    /// 日付が `YYYY-MM-DD` でないとき 400。
    pub fn into_core(self, currency: Currency) -> Result<NewSecuritiesTransaction, ApiError> {
        Ok(NewSecuritiesTransaction {
            account_id: self.account_id,
            instrument_id: self.instrument_id,
            kind: self.kind,
            trade_date: parse_date(&self.trade_date, "trade_date")?,
            contract_date: parse_optional_date(self.contract_date, "contract_date")?,
            quantity: self.quantity,
            price: self.price.map(|value| FxAmount::new(currency, value)),
            gross_amount: FxAmount::new(currency, self.gross_amount),
            fee: FxAmount::new(currency, self.fee),
            fx: self.fx,
            withholding_tax: Yen::new(self.withholding_tax),
            memo: self.memo,
        })
    }
}

/// 証券収益の作成リクエスト。金額は銘柄の通貨の最小単位。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewSecuritiesIncomeDto {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 収益区分（`"dividend"` / `"fund_distribution"` / `"special_return"` / `"interest"`）。
    pub kind: IncomeKind,
    /// 支払日（`YYYY-MM-DD`）。
    pub paid_on: String,
    /// 元通貨額（`> 0`）。
    pub gross_amount: i64,
    /// 外国源泉徴収税額（元通貨、既定 0）。
    #[serde(default)]
    pub foreign_tax: i64,
    /// 円換算のスナップショット（外貨は必須）。
    #[serde(default)]
    pub fx: Option<FxConversion>,
    /// 国内源泉徴収税額（円、既定 0）。
    #[serde(default)]
    pub withholding_tax: i64,
    /// メモ（任意、256 文字以内）。
    #[serde(default)]
    pub memo: Option<String>,
}

impl NewSecuritiesIncomeDto {
    /// 銘柄の通貨でドメインの入力に変換する。
    ///
    /// # Errors
    ///
    /// 日付が `YYYY-MM-DD` でないとき 400。
    pub fn into_core(self, currency: Currency) -> Result<NewSecuritiesIncome, ApiError> {
        Ok(NewSecuritiesIncome {
            account_id: self.account_id,
            instrument_id: self.instrument_id,
            kind: self.kind,
            paid_on: parse_date(&self.paid_on, "paid_on")?,
            gross_amount: FxAmount::new(currency, self.gross_amount),
            foreign_tax: FxAmount::new(currency, self.foreign_tax),
            fx: self.fx,
            withholding_tax: Yen::new(self.withholding_tax),
            memo: self.memo,
        })
    }
}

/// RSU 受給の作成リクエスト。金額は銘柄の通貨の最小単位。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewRsuVestDto {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 権利確定日（`YYYY-MM-DD`）。
    pub vested_on: String,
    /// 株数（`> 0`）。
    pub shares: i64,
    /// 権利確定日の 1 株当たり時価（任意）。
    #[serde(default)]
    pub fair_value: Option<i64>,
    /// 時価総額（`> 0`）。
    pub gross_amount: i64,
    /// 給与算入額の円換算のスナップショット（外貨は必須）。
    #[serde(default)]
    pub fx: Option<FxConversion>,
    /// 取得費の円換算のスナップショット（外貨は必須）。
    #[serde(default)]
    pub cost_fx: Option<FxConversion>,
    /// 外国源泉徴収税額（元通貨、既定 0）。
    #[serde(default)]
    pub foreign_tax: i64,
    /// メモ（任意、256 文字以内）。
    #[serde(default)]
    pub memo: Option<String>,
}

impl NewRsuVestDto {
    /// 銘柄の通貨でドメインの入力に変換する。
    ///
    /// # Errors
    ///
    /// 日付が `YYYY-MM-DD` でないとき 400。
    pub fn into_core(self, currency: Currency) -> Result<NewRsuVest, ApiError> {
        Ok(NewRsuVest {
            account_id: self.account_id,
            instrument_id: self.instrument_id,
            vested_on: parse_date(&self.vested_on, "vested_on")?,
            shares: self.shares,
            fair_value: self.fair_value.map(|value| FxAmount::new(currency, value)),
            gross_amount: FxAmount::new(currency, self.gross_amount),
            fx: self.fx,
            cost_fx: self.cost_fx,
            foreign_tax: FxAmount::new(currency, self.foreign_tax),
            memo: self.memo,
        })
    }
}

/// 譲渡損失繰越の登録・更新リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LossCarryoverDto {
    /// 未控除残高（円、`> 0`）。
    pub amount: i64,
}

/// 外国税額控除繰越の登録・更新リクエスト（年はパスで指定）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCarryoverBodyDto {
    /// 控除限度超過額。
    pub excess: i64,
    /// 所得税の控除余裕額。
    pub income_margin: i64,
    /// 道府県民税の控除余裕額。
    pub prefectural_margin: i64,
    /// 市町村民税の控除余裕額。
    pub municipal_margin: i64,
}

impl ForeignTaxCarryoverBodyDto {
    /// 年分と合わせてドメイン型に変換する。
    #[must_use]
    pub fn into_core(self, year: TaxYear) -> choai_core::tax::ForeignTaxCarryover {
        choai_core::tax::ForeignTaxCarryover {
            year,
            excess: Yen::new(self.excess),
            income_margin: Yen::new(self.income_margin),
            prefectural_margin: Yen::new(self.prefectural_margin),
            municipal_margin: Yen::new(self.municipal_margin),
        }
    }
}

/// 証券取引の応答 DTO。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecuritiesTransactionDto {
    /// 取引 ID。
    pub id: i64,
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 取引区分。
    pub kind: TransactionKind,
    /// 受渡日。
    pub trade_date: String,
    /// 約定日。
    pub contract_date: Option<String>,
    /// 株数・口数。
    pub quantity: i64,
    /// 1 株・1 口当たりの単価。
    pub price: Option<i64>,
    /// 元通貨額。
    pub gross_amount: i64,
    /// 手数料。
    pub fee: i64,
    /// 円換算のスナップショット。
    pub fx: Option<FxConversion>,
    /// 円換算した元通貨額。
    pub yen_gross_amount: i64,
    /// 円換算した手数料。
    pub yen_fee: i64,
    /// 源泉徴収税額。
    pub withholding_tax: i64,
    /// メモ。
    pub memo: Option<String>,
}

impl From<&SecuritiesTransaction> for SecuritiesTransactionDto {
    fn from(value: &SecuritiesTransaction) -> Self {
        Self {
            id: value.id,
            account_id: value.account_id,
            instrument_id: value.instrument_id,
            kind: value.kind,
            trade_date: value.trade_date.as_str().to_owned(),
            contract_date: value
                .contract_date
                .as_ref()
                .map(|date| date.as_str().to_owned()),
            quantity: value.quantity,
            price: value.price.map(FxAmount::minor_units),
            gross_amount: value.gross_amount.minor_units(),
            fee: value.fee.minor_units(),
            fx: value.fx.clone(),
            yen_gross_amount: value.yen_gross_amount.as_i64(),
            yen_fee: value.yen_fee.as_i64(),
            withholding_tax: value.withholding_tax.as_i64(),
            memo: value.memo.clone(),
        }
    }
}

/// 証券収益の応答 DTO。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecuritiesIncomeDto {
    /// 収益 ID。
    pub id: i64,
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 収益区分。
    pub kind: IncomeKind,
    /// 支払日。
    pub paid_on: String,
    /// 元通貨額。
    pub gross_amount: i64,
    /// 外国源泉徴収税額（元通貨）。
    pub foreign_tax: i64,
    /// 円換算のスナップショット。
    pub fx: Option<FxConversion>,
    /// 円換算した元通貨額。
    pub yen_gross_amount: i64,
    /// 円換算した外国源泉徴収税額。
    pub yen_foreign_tax: i64,
    /// 国内源泉徴収税額。
    pub withholding_tax: i64,
    /// メモ。
    pub memo: Option<String>,
}

impl From<&SecuritiesIncome> for SecuritiesIncomeDto {
    fn from(value: &SecuritiesIncome) -> Self {
        Self {
            id: value.id,
            account_id: value.account_id,
            instrument_id: value.instrument_id,
            kind: value.kind,
            paid_on: value.paid_on.as_str().to_owned(),
            gross_amount: value.gross_amount.minor_units(),
            foreign_tax: value.foreign_tax.minor_units(),
            fx: value.fx.clone(),
            yen_gross_amount: value.yen_gross_amount.as_i64(),
            yen_foreign_tax: value.yen_foreign_tax.as_i64(),
            withholding_tax: value.withholding_tax.as_i64(),
            memo: value.memo.clone(),
        }
    }
}

/// RSU 受給の応答 DTO。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RsuVestDto {
    /// RSU 受給 ID。
    pub id: i64,
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 権利確定日。
    pub vested_on: String,
    /// 株数。
    pub shares: i64,
    /// 権利確定日の 1 株当たり時価。
    pub fair_value: Option<i64>,
    /// 時価総額（元通貨）。
    pub gross_amount: i64,
    /// 給与算入額の円換算のスナップショット。
    pub fx: Option<FxConversion>,
    /// 取得費の円換算のスナップショット。
    pub cost_fx: Option<FxConversion>,
    /// 円換算した時価総額（給与算入額）。
    pub yen_amount: i64,
    /// 円換算した取得費。
    pub yen_cost_amount: i64,
    /// 外国源泉徴収税額（元通貨）。
    pub foreign_tax: i64,
    /// 円換算した外国源泉徴収税額。
    pub yen_foreign_tax: i64,
    /// メモ。
    pub memo: Option<String>,
}

impl From<&RsuVest> for RsuVestDto {
    fn from(value: &RsuVest) -> Self {
        Self {
            id: value.id,
            account_id: value.account_id,
            instrument_id: value.instrument_id,
            vested_on: value.vested_on.as_str().to_owned(),
            shares: value.shares,
            fair_value: value.fair_value.map(FxAmount::minor_units),
            gross_amount: value.gross_amount.minor_units(),
            fx: value.fx.clone(),
            cost_fx: value.cost_fx.clone(),
            yen_amount: value.yen_amount.as_i64(),
            yen_cost_amount: value.yen_cost_amount.as_i64(),
            foreign_tax: value.foreign_tax.minor_units(),
            yen_foreign_tax: value.yen_foreign_tax.as_i64(),
            memo: value.memo.clone(),
        }
    }
}

/// 譲渡損失繰越の応答 DTO。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CarryoverLossDto {
    /// 年分。
    pub year: i32,
    /// 未控除残高。
    pub amount: i64,
}

impl From<&CarryoverLoss> for CarryoverLossDto {
    fn from(value: &CarryoverLoss) -> Self {
        Self {
            year: value.year.year(),
            amount: value.amount.as_i64(),
        }
    }
}

/// 申告区分の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccountReportingEntryDto {
    /// 口座 ID。
    pub account_id: i64,
    /// 申告区分（`"report"` / `"omit"`）。
    pub reporting: AccountReporting,
}

/// 配当・利子の課税方法の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DividendTaxationEntryDto {
    /// 口座 ID。
    pub account_id: i64,
    /// 課税方法（`"separate"` / `"omit"`）。
    pub taxation: DividendTaxation,
}

/// 証券税計算のリクエスト（`POST /v1/tax/securities`）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecuritiesTaxRequest {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// 口座ごとの申告区分（未指定は `report`）。
    #[serde(default)]
    pub reporting: Vec<AccountReportingEntryDto>,
    /// 口座ごとの配当・利子の課税方法（未指定は `separate`）。
    #[serde(default)]
    pub dividend_taxation: Vec<DividendTaxationEntryDto>,
    /// 申告する配当等の課税方法（既定は申告分離課税）。
    #[serde(default)]
    pub dividend_method: DividendTaxationMethod,
}

impl SecuritiesTaxRequest {
    /// 申告区分をドメインのタプル列に変換する。
    #[must_use]
    pub fn reporting_tuples(&self) -> Vec<(i64, AccountReporting)> {
        self.reporting
            .iter()
            .map(|entry| (entry.account_id, entry.reporting))
            .collect()
    }

    /// 配当・利子の課税方法をドメイン型に変換する。
    #[must_use]
    pub fn dividend_taxation_entries(&self) -> Vec<DividendTaxationEntry> {
        self.dividend_taxation
            .iter()
            .map(|entry| DividendTaxationEntry {
                account_id: entry.account_id,
                taxation: entry.taxation,
            })
            .collect()
    }
}

/// 証券税計算の結果（`ListedSecuritiesTaxResult` に `/v1/tax/income` 用サマリーを添える）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SecuritiesTaxResultDto {
    /// コアの証券税計算結果（全フィールドをそのまま返す）。
    #[serde(flatten)]
    pub result: ListedSecuritiesTaxResult,
    /// `/v1/tax/income` の `securities` にそのまま渡せるサマリー。
    pub securities_summary: SecuritiesTaxSummaryDto,
}

impl SecuritiesTaxResultDto {
    /// コアの結果から作る。
    #[must_use]
    pub fn from_result(result: ListedSecuritiesTaxResult) -> Self {
        let summary = SecuritiesTaxSummaryDto::from(result.to_tax_summary());
        Self {
            result,
            securities_summary: summary,
        }
    }
}
