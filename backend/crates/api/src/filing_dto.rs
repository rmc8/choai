//! 申告書欄マッピング API のリクエスト・レスポンス DTO。

use choai_core::filing::FilingMapping;
use serde::{Deserialize, Serialize};

use crate::securities_dto::SecuritiesTaxRequest;
use crate::tax_dto::{IncomeTaxRequest, SourceRefDto};

/// 欄マッピングのリクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FilingMappingRequest {
    /// 所得税計算の入力（`/v1/tax/income` と同形）。
    pub income: IncomeTaxRequest,
    /// 証券税計算の入力（`/v1/tax/securities` と同形、任意）。
    #[serde(default)]
    pub securities: Option<SecuritiesTaxRequest>,
}

/// 申告書の 1 欄。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FilingFieldDto {
    /// 所属様式（`"first"` / `"third"` / `"listed_loss_supplementary"`）。
    pub form: String,
    /// 欄の安定キー。
    pub field: String,
    /// 様式上の項目名。
    pub label: String,
    /// 記入する金額（円。負値は △ 対象）。
    pub amount: i64,
}

/// 欄マッピングの応答。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FilingMappingDto {
    /// 対象年分。
    pub tax_year: i32,
    /// 欄一覧（第一表 → 第三表 → 付表）。
    pub fields: Vec<FilingFieldDto>,
    /// 付表の提出が必要か。
    pub requires_supplementary: bool,
    /// 添付・保存の案内。
    pub attachments: Vec<String>,
    /// 前提・注意。
    pub notes: Vec<String>,
    /// 出典。
    pub sources: Vec<SourceRefDto>,
    /// 免責文言。
    pub disclaimer: String,
}

impl From<FilingMapping> for FilingMappingDto {
    fn from(value: FilingMapping) -> Self {
        Self {
            tax_year: value.tax_year.year(),
            fields: value
                .fields
                .into_iter()
                .map(|item| FilingFieldDto {
                    form: item.form.as_str().to_owned(),
                    field: item.field.as_str().to_owned(),
                    label: item.label.to_owned(),
                    amount: item.amount.as_i64(),
                })
                .collect(),
            requires_supplementary: value.requires_supplementary,
            attachments: value.attachments.into_iter().map(str::to_owned).collect(),
            notes: value.notes,
            sources: value.sources.iter().map(SourceRefDto::from).collect(),
            disclaimer: value.disclaimer.to_owned(),
        }
    }
}
