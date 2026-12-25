//! 申告書の欄マッピング（第 2d ゲート）。
//!
//! `TaxCalculationResult` と `ListedSecuritiesTaxResult` から、申告書第一表・第三表（分離課税用）・
//! 付表（上場株式等に係る譲渡損失の損益通算及び繰越控除用）の「どの欄にいくら書くか」を返す。
//! 帳票（PDF・e-Tax）は作らない。金額は `Yen` のまま返し、負値の △ 表示は描画側の責務。
//!
//! 含まないもの: 第二表（所得の内訳・控除内訳）、計算明細書、土地・建物・一般株式等・先物・山林・
//! 退職の各欄、予定納税の入力（第一表 51 は 0 として扱う）、住民税、API / MCP / UI。

#![deny(missing_docs)]

mod first;
mod supplementary;
#[cfg(test)]
mod tests;
mod third;

use serde::{Deserialize, Serialize};

use crate::securities::ListedSecuritiesTaxResult;
use crate::tax::TaxCalculationResult;
use crate::{SourceRef, TaxYear, Yen};

const DISCLAIMER: &str = "本マッピングは欄の転記支援であり、申告書の作成・提出を代行しません。提出前に最新の様式・記載要領と照合してください。";

static SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "国税庁 申告書第一表・第二表【令和8年分以降用】",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/yoshiki/01/shinkokusho/pdf/r08/01.pdf",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 申告書第三表（分離課税用）【令和7年分以降用】",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/syotoku/r08.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 確定申告書付表（上場株式等に係る譲渡損失の損益通算及び繰越控除用）【令和7年分以降用】",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/syotoku/pdf/r07_joto_18-2.pdf",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 令和8年分 所得税及び復興特別所得税の確定申告の手引き",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/tebiki/2026/pdf/001.pdf",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 令和8年分 株式等の譲渡所得等の申告のしかた",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/tebiki/2026/pdf/Q/Q1.pdf",
        checked: "2026-12-25",
    },
];

/// 欄の所属様式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FilingForm {
    /// 申告書第一表。
    First,
    /// 申告書第三表（分離課税用）。
    Third,
    /// 付表（上場株式等に係る譲渡損失の損益通算及び繰越控除用）。
    ListedLossSupplementary,
}

impl FilingForm {
    /// 安定した文字列表現（`serde` と同じ）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::First => "first",
            Self::Third => "third",
            Self::ListedLossSupplementary => "listed_loss_supplementary",
        }
    }
}

/// 欄の安定キー。API / MCP から参照するため改名しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FieldId {
    /// 第一表 収入金額 給与（G13。RSU 算入後）。
    FirstSalaryRevenue,
    /// 第一表 所得金額 ④ 利子。
    FirstInterestIncome,
    /// 第一表 所得金額 ⑤ 配当（総合課税選択分）。
    FirstDividendIncome,
    /// 第一表 所得金額 ⑥ 給与。
    FirstSalaryIncome,
    /// 第一表 所得金額 ⑫ 合計（総合課税分）。
    FirstIncomeTotal,
    /// 第一表 所得から差し引かれる金額 ㉚ 合計。
    FirstDeductionTotal,
    /// 第一表 課税される所得金額 ㉛。
    FirstTaxableIncome,
    /// 第一表 ㉜ 税額（第三表 94 又は ㉛ の税額）。
    FirstTaxOnTaxableIncome,
    /// 第一表 ㉝ 配当控除。
    FirstDividendCredit,
    /// 第一表 ㊷ 差引所得税額。
    FirstIncomeTaxAfterCredits,
    /// 第一表 ㊹ 再差引所得税額（基準所得税額）。
    FirstBaseIncomeTax,
    /// 第一表 ㊺ 復興特別所得税額。
    FirstReconstructionTax,
    /// 第一表 ㊻ 所得税及び復興特別所得税の額。
    FirstTotalIncomeTax,
    /// 第一表 ㊼・㊽ 外国税額控除等。
    FirstForeignTaxCredit,
    /// 第一表 ㊾ 源泉徴収税額。
    FirstWithholdingTax,
    /// 第一表 50 申告納税額。
    FirstTaxPayable,
    /// 第一表 51 予定納税額（未入力のため 0）。
    FirstPrepaidTax,
    /// 第一表 52 第3期分の税額のうち納める税金。
    FirstTaxToPay,
    /// 第一表 53 還付される税金。
    FirstTaxRefund,
    /// 第三表 収入金額 ㋗ 上場株式等の譲渡。
    ThirdListedProceeds,
    /// 第三表 収入金額 ㋘ 上場株式等の配当等。
    ThirdListedDividendProceeds,
    /// 第三表 73 上場株式等の譲渡所得等。
    ThirdListedGain,
    /// 第三表 74 上場株式等の配当等。
    ThirdListedDividendIncome,
    /// 第三表 78 課税される所得金額（⑫対応分）。
    ThirdTaxableComprehensive,
    /// 第三表 81 課税される所得金額（72・73対応分）。
    ThirdTaxableListedGain,
    /// 第三表 82 課税される所得金額（74対応分）。
    ThirdTaxableListedDividends,
    /// 第三表 86 78対応分の税額。
    ThirdTaxComprehensive,
    /// 第三表 89 81対応分の税額。
    ThirdTaxListedGain,
    /// 第三表 90 82対応分の税額。
    ThirdTaxListedDividends,
    /// 第三表 94 合計（第一表 ㉜ へ）。
    ThirdTaxTotal,
    /// 第三表 95 本年分の72,73から差し引く繰越損失額。
    ThirdCarryoverUsedOnGain,
    /// 第三表 96 翌年以後に繰り越される損失の金額。
    ThirdCarryoverOut,
    /// 第三表 97 本年分の74から差し引く繰越損失額。
    ThirdCarryoverUsedOnDividends,
    /// 第三表 102 上場株式等の譲渡所得等の源泉徴収税額の合計額。
    ThirdListedWithholdingTax,
    /// 付表 1面 ① 上場株式等に係る譲渡所得等の金額。
    SuppListedGainBeforeOffset,
    /// 付表 1面 ② 上場株式等に係る譲渡損失の金額。
    SuppListedLossBeforeOffset,
    /// 付表 1面 ③ 本年分の損益通算前の上場株式等に係る譲渡損失の金額。
    SuppOffsetLossBefore,
    /// 付表 1面 ④ 本年分の損益通算前の分離課税配当所得等金額。
    SuppDividendBeforeOffset,
    /// 付表 1面 ⑤ 本年分の損益通算後の上場株式等に係る譲渡損失の金額。
    SuppListedLossAfterOffset,
    /// 付表 1面 ⑥ 本年分の損益通算後の分離課税配当所得等金額。
    SuppDividendAfterOffset,
    /// 付表 2面 ⑦ 本年の2年前分の翌年以後に繰り越される譲渡損失。
    SuppCarryoverRemainYearMinus2,
    /// 付表 2面 ⑧ 前年分の翌年以後に繰り越される譲渡損失。
    SuppCarryoverRemainPrevious,
    /// 付表 2面 ⑨ 本年分で譲渡所得等の金額から差し引く譲渡損失の合計額。
    SuppCarryoverUsedOnGain,
    /// 付表 2面 ⑩ 本年分で分離課税配当所得等金額から差し引く譲渡損失の合計額。
    SuppCarryoverUsedOnDividends,
    /// 付表 2面 ⑪ 翌年以後に繰り越される上場株式等に係る譲渡損失の金額。
    SuppCarryoverOut,
    /// 付表 2面 ⑫ 前年から繰り越された損失を控除した後の本年分の分離課税配当所得等金額。
    SuppDividendAfterCarryover,
}

impl FieldId {
    /// 安定した文字列表現（`serde` と同じ）。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::FirstSalaryRevenue => "first_salary_revenue",
            Self::FirstInterestIncome => "first_interest_income",
            Self::FirstDividendIncome => "first_dividend_income",
            Self::FirstSalaryIncome => "first_salary_income",
            Self::FirstIncomeTotal => "first_income_total",
            Self::FirstDeductionTotal => "first_deduction_total",
            Self::FirstTaxableIncome => "first_taxable_income",
            Self::FirstTaxOnTaxableIncome => "first_tax_on_taxable_income",
            Self::FirstDividendCredit => "first_dividend_credit",
            Self::FirstIncomeTaxAfterCredits => "first_income_tax_after_credits",
            Self::FirstBaseIncomeTax => "first_base_income_tax",
            Self::FirstReconstructionTax => "first_reconstruction_tax",
            Self::FirstTotalIncomeTax => "first_total_income_tax",
            Self::FirstForeignTaxCredit => "first_foreign_tax_credit",
            Self::FirstWithholdingTax => "first_withholding_tax",
            Self::FirstTaxPayable => "first_tax_payable",
            Self::FirstPrepaidTax => "first_prepaid_tax",
            Self::FirstTaxToPay => "first_tax_to_pay",
            Self::FirstTaxRefund => "first_tax_refund",
            Self::ThirdListedProceeds => "third_listed_proceeds",
            Self::ThirdListedDividendProceeds => "third_listed_dividend_proceeds",
            Self::ThirdListedGain => "third_listed_gain",
            Self::ThirdListedDividendIncome => "third_listed_dividend_income",
            Self::ThirdTaxableComprehensive => "third_taxable_comprehensive",
            Self::ThirdTaxableListedGain => "third_taxable_listed_gain",
            Self::ThirdTaxableListedDividends => "third_taxable_listed_dividends",
            Self::ThirdTaxComprehensive => "third_tax_comprehensive",
            Self::ThirdTaxListedGain => "third_tax_listed_gain",
            Self::ThirdTaxListedDividends => "third_tax_listed_dividends",
            Self::ThirdTaxTotal => "third_tax_total",
            Self::ThirdCarryoverUsedOnGain => "third_carryover_used_on_gain",
            Self::ThirdCarryoverOut => "third_carryover_out",
            Self::ThirdCarryoverUsedOnDividends => "third_carryover_used_on_dividends",
            Self::ThirdListedWithholdingTax => "third_listed_withholding_tax",
            Self::SuppListedGainBeforeOffset => "supp_listed_gain_before_offset",
            Self::SuppListedLossBeforeOffset => "supp_listed_loss_before_offset",
            Self::SuppOffsetLossBefore => "supp_offset_loss_before",
            Self::SuppDividendBeforeOffset => "supp_dividend_before_offset",
            Self::SuppListedLossAfterOffset => "supp_listed_loss_after_offset",
            Self::SuppDividendAfterOffset => "supp_dividend_after_offset",
            Self::SuppCarryoverRemainYearMinus2 => "supp_carryover_remain_year_minus2",
            Self::SuppCarryoverRemainPrevious => "supp_carryover_remain_previous",
            Self::SuppCarryoverUsedOnGain => "supp_carryover_used_on_gain",
            Self::SuppCarryoverUsedOnDividends => "supp_carryover_used_on_dividends",
            Self::SuppCarryoverOut => "supp_carryover_out",
            Self::SuppDividendAfterCarryover => "supp_dividend_after_carryover",
        }
    }

    /// 様式上の欄番号・区分と項目名。
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FirstSalaryRevenue => "収入金額 給与（G13）",
            Self::FirstInterestIncome => "所得金額 ④ 利子",
            Self::FirstDividendIncome => "所得金額 ⑤ 配当",
            Self::FirstSalaryIncome => "所得金額 ⑥ 給与",
            Self::FirstIncomeTotal => "所得金額 ⑫ 合計",
            Self::FirstDeductionTotal => "所得から差し引かれる金額 ㉚ 合計",
            Self::FirstTaxableIncome => "課税される所得金額 ㉛",
            Self::FirstTaxOnTaxableIncome => "㉜ 上の㉛に対する税額又は第三表の94",
            Self::FirstDividendCredit => "配当控除 ㉝",
            Self::FirstIncomeTaxAfterCredits => "差引所得税額 ㊷",
            Self::FirstBaseIncomeTax => "再差引所得税額（基準所得税額） ㊹",
            Self::FirstReconstructionTax => "復興特別所得税額 ㊺",
            Self::FirstTotalIncomeTax => "所得税及び復興特別所得税の額 ㊻",
            Self::FirstForeignTaxCredit => "外国税額控除等 ㊼・㊽",
            Self::FirstWithholdingTax => "源泉徴収税額 ㊾",
            Self::FirstTaxPayable => "申告納税額 50",
            Self::FirstPrepaidTax => "予定納税額 51",
            Self::FirstTaxToPay => "第3期分の税額のうち納める税金 52",
            Self::FirstTaxRefund => "還付される税金 53",
            Self::ThirdListedProceeds => "収入金額 ㋗ 上場株式等の譲渡",
            Self::ThirdListedDividendProceeds => "収入金額 ㋘ 上場株式等の配当等",
            Self::ThirdListedGain => "73 上場株式等の譲渡所得等",
            Self::ThirdListedDividendIncome => "74 上場株式等の配当等",
            Self::ThirdTaxableComprehensive => "78 課税される所得金額（⑫対応分）",
            Self::ThirdTaxableListedGain => "81 課税される所得金額（72・73対応分）",
            Self::ThirdTaxableListedDividends => "82 課税される所得金額（74対応分）",
            Self::ThirdTaxComprehensive => "86 78対応分の税額",
            Self::ThirdTaxListedGain => "89 81対応分の税額",
            Self::ThirdTaxListedDividends => "90 82対応分の税額",
            Self::ThirdTaxTotal => "94 合計（第一表の㉜へ）",
            Self::ThirdCarryoverUsedOnGain => "95 本年分の72,73から差し引く繰越損失額",
            Self::ThirdCarryoverOut => "96 翌年以後に繰り越される損失の金額",
            Self::ThirdCarryoverUsedOnDividends => "97 本年分の74から差し引く繰越損失額",
            Self::ThirdListedWithholdingTax => "102 上場株式等の譲渡所得等の源泉徴収税額の合計額",
            Self::SuppListedGainBeforeOffset => "付表 1面 ① 上場株式等に係る譲渡所得等の金額",
            Self::SuppListedLossBeforeOffset => "付表 1面 ② 上場株式等に係る譲渡損失の金額",
            Self::SuppOffsetLossBefore => {
                "付表 1面 ③ 本年分の損益通算前の上場株式等に係る譲渡損失の金額"
            }
            Self::SuppDividendBeforeOffset => {
                "付表 1面 ④ 本年分の損益通算前の分離課税配当所得等金額"
            }
            Self::SuppListedLossAfterOffset => {
                "付表 1面 ⑤ 本年分の損益通算後の上場株式等に係る譲渡損失の金額"
            }
            Self::SuppDividendAfterOffset => {
                "付表 1面 ⑥ 本年分の損益通算後の分離課税配当所得等金額"
            }
            Self::SuppCarryoverRemainYearMinus2 => {
                "付表 2面 ⑦ 本年の2年前分の翌年以後に繰り越される譲渡損失の金額"
            }
            Self::SuppCarryoverRemainPrevious => {
                "付表 2面 ⑧ 前年分の翌年以後に繰り越される譲渡損失の金額"
            }
            Self::SuppCarryoverUsedOnGain => {
                "付表 2面 ⑨ 本年分で上場株式等に係る譲渡所得等の金額から差し引く譲渡損失の金額の合計額"
            }
            Self::SuppCarryoverUsedOnDividends => {
                "付表 2面 ⑩ 本年分で分離課税配当所得等金額から差し引く譲渡損失の金額の合計額"
            }
            Self::SuppCarryoverOut => {
                "付表 2面 ⑪ 翌年以後に繰り越される上場株式等に係る譲渡損失の金額"
            }
            Self::SuppDividendAfterCarryover => {
                "付表 2面 ⑫ 前年から繰り越された譲渡損失を控除した後の本年分の分離課税配当所得等金額"
            }
        }
    }

    /// 所属様式。
    #[must_use]
    pub const fn form(self) -> FilingForm {
        match self {
            Self::FirstSalaryRevenue
            | Self::FirstInterestIncome
            | Self::FirstDividendIncome
            | Self::FirstSalaryIncome
            | Self::FirstIncomeTotal
            | Self::FirstDeductionTotal
            | Self::FirstTaxableIncome
            | Self::FirstTaxOnTaxableIncome
            | Self::FirstDividendCredit
            | Self::FirstIncomeTaxAfterCredits
            | Self::FirstBaseIncomeTax
            | Self::FirstReconstructionTax
            | Self::FirstTotalIncomeTax
            | Self::FirstForeignTaxCredit
            | Self::FirstWithholdingTax
            | Self::FirstTaxPayable
            | Self::FirstPrepaidTax
            | Self::FirstTaxToPay
            | Self::FirstTaxRefund => FilingForm::First,
            Self::ThirdListedProceeds
            | Self::ThirdListedDividendProceeds
            | Self::ThirdListedGain
            | Self::ThirdListedDividendIncome
            | Self::ThirdTaxableComprehensive
            | Self::ThirdTaxableListedGain
            | Self::ThirdTaxableListedDividends
            | Self::ThirdTaxComprehensive
            | Self::ThirdTaxListedGain
            | Self::ThirdTaxListedDividends
            | Self::ThirdTaxTotal
            | Self::ThirdCarryoverUsedOnGain
            | Self::ThirdCarryoverOut
            | Self::ThirdCarryoverUsedOnDividends
            | Self::ThirdListedWithholdingTax => FilingForm::Third,
            Self::SuppListedGainBeforeOffset
            | Self::SuppListedLossBeforeOffset
            | Self::SuppOffsetLossBefore
            | Self::SuppDividendBeforeOffset
            | Self::SuppListedLossAfterOffset
            | Self::SuppDividendAfterOffset
            | Self::SuppCarryoverRemainYearMinus2
            | Self::SuppCarryoverRemainPrevious
            | Self::SuppCarryoverUsedOnGain
            | Self::SuppCarryoverUsedOnDividends
            | Self::SuppCarryoverOut
            | Self::SuppDividendAfterCarryover => FilingForm::ListedLossSupplementary,
        }
    }
}

/// 1 欄分の記入値。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FilingField {
    /// 所属様式。
    pub form: FilingForm,
    /// 欄の安定キー。
    pub field: FieldId,
    /// 様式上の項目名。
    pub label: &'static str,
    /// 記入する金額（円）。第一表・第三表は負値（△ 表示対象）を取り得る。付表は非負。
    pub amount: Yen,
}

/// 欄マッピングの入力。
#[derive(Debug, Clone, Copy)]
pub struct FilingMappingInput<'a> {
    /// 所得税全体の計算結果。
    pub tax: &'a TaxCalculationResult,
    /// 上場株式等の計算結果。`None` なら分離課税所得なしとして第一表のみを返す。
    pub securities: Option<&'a ListedSecuritiesTaxResult>,
}

/// 欄マッピングの結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FilingMapping {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 欄一覧（第一表 → 第三表 → 付表。各様式内は欄順）。
    pub fields: Vec<FilingField>,
    /// 付表の提出が必要か（譲渡損失の通算・繰越がある年）。
    pub requires_supplementary: bool,
    /// 添付・保存の案内。
    pub attachments: Vec<&'static str>,
    /// 前提・注意。
    pub notes: Vec<String>,
    /// 出典。
    pub sources: Vec<SourceRef>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

/// 欄マッピングのエラー。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FilingError {
    /// 金額の加減算が `i64` の範囲を超えた。
    AmountOverflow,
}

impl std::fmt::Display for FilingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::AmountOverflow => f.write_str("金額の合計が範囲を超えました"),
        }
    }
}

impl std::error::Error for FilingError {}

impl From<crate::KernelError> for FilingError {
    fn from(_: crate::KernelError) -> Self {
        Self::AmountOverflow
    }
}

/// 計算結果を申告書の欄へマッピングする。
///
/// 第三表・付表は `securities` がある場合のみ返す。付表の欄は損失・繰越がない年でも 0 で返し、
/// 提出の要否は [`FilingMapping::requires_supplementary`] で示す。
///
/// # Errors
///
/// 金額の加減算が `i64` の範囲を超えたとき（[`FilingError::AmountOverflow`]）。
pub fn map_filing(input: &FilingMappingInput<'_>) -> Result<FilingMapping, FilingError> {
    let tax = input.tax;
    let mut fields = Vec::new();
    let third = match input.securities {
        Some(securities) => Some(third::build(tax, securities)?),
        None => None,
    };
    let supp = match input.securities {
        Some(securities) => Some(supplementary::build(securities)?),
        None => None,
    };
    let first = first::build(tax, third.as_ref().map(|third| third.tax_total))?;
    fields.extend(first);
    if let Some(third) = &third {
        fields.extend(third.fields.iter().cloned());
    }
    let requires_supplementary = supp.as_ref().is_some_and(|s| s.requires_supplementary);
    if let Some(supp) = &supp {
        fields.extend(supp.fields.iter().cloned());
    }
    let mut attachments = Vec::new();
    if third.is_some() {
        attachments.push("株式等に係る譲渡所得等の金額の計算明細書");
    }
    if requires_supplementary {
        attachments.push("確定申告書付表（上場株式等に係る譲渡損失の損益通算及び繰越控除用）");
        attachments.push("付表は翌年以後の申告でも必要になるため控えを保存");
    }
    let mut notes = vec![
        "第一表 51（予定納税額）は未入力のため 0 として 52・53 を算出。予定納税がある場合は第一表で調整。"
            .to_string(),
    ];
    if third.is_some() {
        notes.push(
            "分離課税の所得があるため第一表の「分離」欄（G04）を選択し、第三表・付表の転記を確認。"
                .to_string(),
        );
    }
    if requires_supplementary {
        notes.push(
            "付表の赤字は△を付けずに記入。第三表 73 へは ⑤ を△付きで、74 へは ⑥ を転記。"
                .to_string(),
        );
    }
    Ok(FilingMapping {
        tax_year: tax.tax_year,
        fields,
        requires_supplementary,
        attachments,
        notes,
        sources: SOURCES.to_vec(),
        disclaimer: DISCLAIMER,
    })
}

fn field(form: FilingForm, field: FieldId, amount: Yen) -> FilingField {
    debug_assert_eq!(form, field.form(), "様式が欄の所属と一致しない");
    FilingField {
        form,
        field,
        label: field.label(),
        amount,
    }
}
