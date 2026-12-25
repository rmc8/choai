use serde::{Deserialize, Serialize};

use crate::{IsoDate, TaxYear, Yen};

/// 消費税区分。税額計算は `tax-calc` が行う。既定は `OutOfScope`（不課税・対象外）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TaxCategory {
    /// 不課税・対象外。
    #[default]
    OutOfScope,
    /// 非課税。
    Exempt,
    /// 課税売上（10%）。
    #[serde(rename = "taxable_sale_10")]
    TaxableSale10,
    /// 課税売上（軽減 8%）。
    #[serde(rename = "taxable_sale_8")]
    TaxableSale8,
    /// 課税仕入（10%）。
    #[serde(rename = "taxable_purchase_10")]
    TaxablePurchase10,
    /// 課税仕入（軽減 8%）。
    #[serde(rename = "taxable_purchase_8")]
    TaxablePurchase8,
}

impl TaxCategory {
    /// `DB` / `JSON` 用の小文字表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OutOfScope => "out_of_scope",
            Self::Exempt => "exempt",
            Self::TaxableSale10 => "taxable_sale_10",
            Self::TaxableSale8 => "taxable_sale_8",
            Self::TaxablePurchase10 => "taxable_purchase_10",
            Self::TaxablePurchase8 => "taxable_purchase_8",
        }
    }

    /// 小文字表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "out_of_scope" => Some(Self::OutOfScope),
            "exempt" => Some(Self::Exempt),
            "taxable_sale_10" => Some(Self::TaxableSale10),
            "taxable_sale_8" => Some(Self::TaxableSale8),
            "taxable_purchase_10" => Some(Self::TaxablePurchase10),
            "taxable_purchase_8" => Some(Self::TaxablePurchase8),
            _ => None,
        }
    }
}

/// 仕訳明細。金額は正。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalLine {
    /// 借方か貸方か。
    pub side: crate::ledger::Side,
    /// 勘定科目コード。
    pub account_code: String,
    /// 金額（正）。
    pub amount: Yen,
    /// 消費税区分。
    pub tax_category: TaxCategory,
}

/// 登録・更新の入力。会計年度は日付から導出する。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewJournal {
    /// 取引日。
    pub date: IsoDate,
    /// 摘要（1〜256 文字）。
    pub description: String,
    /// 取引先（任意。`Some` なら 1〜128 文字）。
    pub counterparty: Option<String>,
    /// 出所・由来（1〜64 文字）。
    pub source: String,
    /// 明細（2 行以上、貸借一致）。
    pub lines: Vec<JournalLine>,
}

/// 保存済みの仕訳。`fiscal_year` は日付の暦年、`content_hash` は保存値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    /// 仕訳 ID。
    pub id: i64,
    /// 会計年度（日付の暦年）。
    pub fiscal_year: TaxYear,
    /// 取引日。
    pub date: IsoDate,
    /// 摘要。
    pub description: String,
    /// 取引先。
    pub counterparty: Option<String>,
    /// 出所・由来。
    pub source: String,
    /// 正規化内容の `SHA-256`（小文字 16 進 64 文字）。
    pub content_hash: String,
    /// 明細。
    pub lines: Vec<JournalLine>,
}

/// 検証済みの入力。会計年度と `content_hash` を確定したもの。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedJournal {
    /// 日付の暦年。
    pub fiscal_year: TaxYear,
    /// 正規化内容の `SHA-256`。
    pub content_hash: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tax_category_roundtrips() {
        for category in [
            TaxCategory::OutOfScope,
            TaxCategory::Exempt,
            TaxCategory::TaxableSale10,
            TaxCategory::TaxableSale8,
            TaxCategory::TaxablePurchase10,
            TaxCategory::TaxablePurchase8,
        ] {
            assert_eq!(TaxCategory::parse(category.as_str()), Some(category));
            let json = serde_json::to_string(&category).unwrap();
            assert_eq!(json, format!("\"{}\"", category.as_str()));
            let back: TaxCategory = serde_json::from_str(&json).unwrap();
            assert_eq!(back, category);
        }
        assert_eq!(TaxCategory::parse("unknown"), None);
        assert_eq!(TaxCategory::default(), TaxCategory::OutOfScope);
    }
}
