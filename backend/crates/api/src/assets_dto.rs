//! 固定資産台帳・減価償却 API のリクエスト・レスポンス DTO。

use choai_core::ledger::assets::{
    AssetClass, DepreciationEntry, DepreciationMethod, DepreciationPost, DepreciationPostSummary,
    ExpensePolicy, FixedAsset, NewFixedAsset, PostedDepreciation,
};
use choai_core::{IsoDate, Yen};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;

fn parse_date(value: &str, field: &str) -> Result<IsoDate, ApiError> {
    IsoDate::new(value).map_err(|err| ApiError::BadRequest(format!("{field} が不正です: {err}")))
}

/// 固定資産の登録・更新リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewFixedAssetDto {
    /// 資産名（1〜128 文字）。
    pub name: String,
    /// 資産区分（`snake_case`）。
    pub class: String,
    /// 取得日（`YYYY-MM-DD`）。
    pub acquisition_date: String,
    /// 業務の用に供した日（`YYYY-MM-DD`）。
    pub service_start_date: String,
    /// 取得価額（円）。
    pub acquisition_cost: i64,
    /// 耐用年数（`depreciable` のとき必須、2..=50）。
    #[serde(default)]
    pub useful_life_years: Option<u16>,
    /// 償却方法（`"straight_line"` / `"declining_balance"`）。
    #[serde(default)]
    pub method: Option<String>,
    /// 取得価額の扱い（`"depreciable"` / `"immediate_expense"` / `"small_business_special"`）。
    pub policy: String,
    /// 使用可能期間が 1 年未満か。
    #[serde(default)]
    pub is_short_life: bool,
    /// 貸付けの用に供する資産か。
    #[serde(default)]
    pub is_for_leasing: bool,
    /// 資産勘定の科目コード。
    pub asset_account_code: String,
    /// 減価償却累計額の科目コード（間接法のとき指定）。
    #[serde(default)]
    pub accumulated_depreciation_account_code: Option<String>,
    /// 減価償却費の科目コード。
    pub depreciation_expense_account_code: String,
}

impl NewFixedAssetDto {
    /// ドメインの登録・更新入力に変換する。
    ///
    /// # Errors
    ///
    /// 資産区分・償却方法・取得価額の扱い・日付が不正なとき 400。
    pub fn into_core(self) -> Result<NewFixedAsset, ApiError> {
        let class = AssetClass::parse(&self.class)
            .ok_or_else(|| ApiError::BadRequest(format!("class が不正です: {}", self.class)))?;
        let method = self
            .method
            .map(|value| {
                DepreciationMethod::parse(&value)
                    .ok_or_else(|| ApiError::BadRequest(format!("method が不正です: {value}")))
            })
            .transpose()?;
        let policy = ExpensePolicy::parse(&self.policy)
            .ok_or_else(|| ApiError::BadRequest(format!("policy が不正です: {}", self.policy)))?;
        Ok(NewFixedAsset {
            name: self.name,
            class,
            acquisition_date: parse_date(&self.acquisition_date, "acquisition_date")?,
            service_start_date: parse_date(&self.service_start_date, "service_start_date")?,
            acquisition_cost: Yen::new(self.acquisition_cost),
            useful_life_years: self.useful_life_years,
            method,
            policy,
            is_short_life: self.is_short_life,
            is_for_leasing: self.is_for_leasing,
            asset_account_code: self.asset_account_code,
            accumulated_depreciation_account_code: self.accumulated_depreciation_account_code,
            depreciation_expense_account_code: self.depreciation_expense_account_code,
        })
    }
}

/// 固定資産の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FixedAssetDto {
    /// 資産 ID。
    pub id: i64,
    /// 資産名。
    pub name: String,
    /// 資産区分（`snake_case`）。
    pub class: &'static str,
    /// 取得日（`YYYY-MM-DD`）。
    pub acquisition_date: String,
    /// 業務の用に供した日（`YYYY-MM-DD`）。
    pub service_start_date: String,
    /// 取得価額（円）。
    pub acquisition_cost: i64,
    /// 耐用年数。
    pub useful_life_years: Option<u16>,
    /// 償却方法。
    pub method: Option<&'static str>,
    /// 取得価額の扱い。
    pub policy: &'static str,
    /// 使用可能期間が 1 年未満か。
    pub is_short_life: bool,
    /// 貸付けの用に供する資産か。
    pub is_for_leasing: bool,
    /// 資産勘定の科目コード。
    pub asset_account_code: String,
    /// 減価償却累計額の科目コード。
    pub accumulated_depreciation_account_code: Option<String>,
    /// 減価償却費の科目コード。
    pub depreciation_expense_account_code: String,
}

impl From<FixedAsset> for FixedAssetDto {
    fn from(value: FixedAsset) -> Self {
        Self {
            id: value.id,
            name: value.name,
            class: value.class.as_str(),
            acquisition_date: value.acquisition_date.as_str().to_owned(),
            service_start_date: value.service_start_date.as_str().to_owned(),
            acquisition_cost: value.acquisition_cost.as_i64(),
            useful_life_years: value.useful_life_years,
            method: value.method.map(DepreciationMethod::as_str),
            policy: value.policy.as_str(),
            is_short_life: value.is_short_life,
            is_for_leasing: value.is_for_leasing,
            asset_account_code: value.asset_account_code,
            accumulated_depreciation_account_code: value.accumulated_depreciation_account_code,
            depreciation_expense_account_code: value.depreciation_expense_account_code,
        }
    }
}

/// 償却スケジュール 1 年分の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DepreciationEntryDto {
    /// 資産 ID。
    pub asset_id: i64,
    /// 対象年度。
    pub fiscal_year: i32,
    /// 期首帳簿価額（円）。
    pub opening_book_value: i64,
    /// その年の償却費（円）。
    pub depreciation: i64,
    /// 期末帳簿価額（円）。
    pub closing_book_value: i64,
    /// その年の業務供用月数（1..=12）。
    pub months_used: u8,
    /// 適用した償却方法（少額資産は `null`）。
    pub method_applied: Option<&'static str>,
    /// 定率法で改定償却率に切り替わったか。
    pub switched_to_revised: bool,
    /// 取得価額の扱い。
    pub policy: &'static str,
}

impl From<DepreciationEntry> for DepreciationEntryDto {
    fn from(value: DepreciationEntry) -> Self {
        Self {
            asset_id: value.asset_id,
            fiscal_year: value.fiscal_year.year(),
            opening_book_value: value.opening_book_value.as_i64(),
            depreciation: value.depreciation.as_i64(),
            closing_book_value: value.closing_book_value.as_i64(),
            months_used: value.months_used,
            method_applied: value.method_applied.map(DepreciationMethod::as_str),
            switched_to_revised: value.switched_to_revised,
            policy: value.policy.as_str(),
        }
    }
}

/// 記帳済み償却費の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DepreciationPostDto {
    /// 償却計算結果。
    pub entry: DepreciationEntryDto,
    /// 紐づく仕訳 ID。
    pub journal_id: Option<i64>,
}

impl From<DepreciationPost> for DepreciationPostDto {
    fn from(value: DepreciationPost) -> Self {
        Self {
            entry: value.entry.into(),
            journal_id: value.journal_id,
        }
    }
}

/// 減価償却費記帳のリクエスト。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostDepreciationRequest {
    /// 対象年度。
    pub fiscal_year: i32,
}

/// 帳簿への記帳結果 1 件の応答。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PostedDepreciationDto {
    /// 資産 ID。
    pub asset_id: i64,
    /// 対象年度。
    pub fiscal_year: i32,
    /// 作成した仕訳 ID。
    pub journal_id: i64,
    /// 記帳した償却費（円）。
    pub depreciation: i64,
}

impl From<PostedDepreciation> for PostedDepreciationDto {
    fn from(value: PostedDepreciation) -> Self {
        Self {
            asset_id: value.asset_id,
            fiscal_year: value.fiscal_year.year(),
            journal_id: value.journal_id,
            depreciation: value.depreciation.as_i64(),
        }
    }
}

/// 帳簿への記帳結果の応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DepreciationPostSummaryDto {
    /// 新規に記帳した明細。
    pub posted: Vec<PostedDepreciationDto>,
    /// 既に記帳済みでスキップした件数。
    pub skipped: usize,
    /// 新規に記帳した償却費の合計（円）。
    pub total_depreciation: i64,
}

impl From<DepreciationPostSummary> for DepreciationPostSummaryDto {
    fn from(value: DepreciationPostSummary) -> Self {
        Self {
            posted: value.posted.into_iter().map(Into::into).collect(),
            skipped: value.skipped,
            total_depreciation: value.total_depreciation.as_i64(),
        }
    }
}
