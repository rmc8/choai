use serde::{Deserialize, Serialize};

use crate::{SourceRef, TaxYear, Yen};

/// 青色申告特別控除の区分。`None` は白色申告（控除なし）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum BlueDeduction {
    /// 白色申告（控除なし）。
    None,
    /// 10 万円。
    TenMan,
    /// 55 万円。
    FiftyFiveMan,
    /// 65 万円。
    SixtyFiveMan,
}

impl BlueDeduction {
    /// 控除額（円）。
    #[must_use]
    pub const fn amount(self) -> Yen {
        match self {
            Self::None => Yen::ZERO,
            Self::TenMan => Yen::new(100_000),
            Self::FiftyFiveMan => Yen::new(550_000),
            Self::SixtyFiveMan => Yen::new(650_000),
        }
    }
}

/// 生命保険料の年間支払額（所得税の生命保険料控除）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeInsurancePaid {
    /// 新契約の一般生命保険料。
    pub general_new: Yen,
    /// 旧契約の一般生命保険料。
    pub general_old: Yen,
    /// 介護医療保険料（新契約）。
    pub medical_care: Yen,
    /// 個人年金保険料（新契約）。
    pub pension_new: Yen,
    /// 個人年金保険料（旧契約）。
    pub pension_old: Yen,
}

/// 令和8年分の生命保険料控除の子育て特例の適用区分。
///
/// `bool` 引数を避けるために列挙型で表す。令和7年分では常に通常の控除額になる。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LifeInsuranceSpecial {
    /// 子育て特例を適用しない。
    None,
    /// 23 歳未満の扶養親族がいる（令和8年分のみ適用）。
    DependentUnder23,
}

/// 医療費控除の計算方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MedicalMethod {
    /// 通常の医療費控除とセルフメディケーション税制の大きい方（同額なら通常）。
    Auto,
    /// 通常の医療費控除。
    Normal,
    /// セルフメディケーション税制（対象要件を満たす場合）。
    SelfMedication,
}

/// 医療費控除の入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MedicalExpenseInput {
    /// 支払った医療費。
    pub expenses: Yen,
    /// 保険金・高額療養費等で補てんされる金額（対象医療費を上限とした合計）。
    pub reimbursed: Yen,
    /// セルフメディケーション対象の購入費。
    pub self_medication_expenses: Yen,
    /// 健康診断・予防接種等の一定の取組をしているか。
    pub self_medication_eligible: bool,
    /// 計算方法。
    pub method: MedicalMethod,
}

impl MedicalExpenseInput {
    /// 医療費の入力がない状態（すべて 0、`Auto`、取組なし）。
    #[must_use]
    pub const fn zero() -> Self {
        Self {
            expenses: Yen::ZERO,
            reimbursed: Yen::ZERO,
            self_medication_expenses: Yen::ZERO,
            self_medication_eligible: false,
            method: MedicalMethod::Auto,
        }
    }
}

/// 所得税計算の入力。金額はすべて年額・円・0 以上。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomeTaxInput {
    /// 対象年分（2025 = 令和7年分、2026 = 令和8年分）。
    pub tax_year: TaxYear,
    /// 給与収入（源泉徴収票の支払金額）。
    pub salary_revenue: Yen,
    /// 所得金額調整控除の対象（23 歳未満の扶養親族等）か。
    pub income_adjustment_eligible: bool,
    /// 事業収入。
    pub business_revenue: Yen,
    /// 事業の必要経費。
    pub business_expenses: Yen,
    /// 青色申告特別控除の区分。
    pub blue_deduction: BlueDeduction,
    /// その他の雑所得（仮想通貨の詳細計算は後続）。
    pub misc_income: Yen,
    /// 社会保険料控除の対象額。
    pub social_insurance: Yen,
    /// 小規模企業共済等掛金控除の対象額（iDeCo + 小規模企業共済）。
    pub small_business_mutual_aid: Yen,
    /// 生命保険料の支払額。
    pub life_insurance: LifeInsurancePaid,
    /// 23 歳未満の扶養親族がいるか（令和8年分の生命保険料控除の子育て特例）。
    pub dependent_under_23: bool,
    /// 地震保険料の支払額。
    pub earthquake_insurance: Yen,
    /// 旧長期損害保険料の支払額。
    pub old_long_term_insurance: Yen,
    /// 医療費控除の入力。
    pub medical: MedicalExpenseInput,
    /// ふるさと納税等の寄附金（所得税の寄附金控除）。
    pub donations: Yen,
    /// 本モジュール外の所得控除（配偶者・扶養・障害者等）の合計。
    pub other_deductions: Yen,
    /// 源泉徴収税額（所得税及び復興特別所得税）。
    pub withholding_tax: Yen,
}

/// 所得の内訳。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IncomeBreakdown {
    /// 給与収入。
    pub salary_revenue: Yen,
    /// 所得金額調整控除前の給与所得。
    pub salary_income_before_adjustment: Yen,
    /// 所得金額調整控除。
    pub income_adjustment: Yen,
    /// 所得金額調整控除後の給与所得。
    pub salary_income: Yen,
    /// 事業収入。
    pub business_revenue: Yen,
    /// 事業の必要経費。
    pub business_expenses: Yen,
    /// 適用した青色申告特別控除。
    pub blue_deduction_applied: Yen,
    /// 事業所得（損失は負値）。
    pub business_income: Yen,
    /// その他の雑所得。
    pub misc_income: Yen,
    /// 合計所得金額（負値なら 0 に丸めた値）。
    pub total_income: Yen,
}

/// 所得控除の内訳。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeductionBreakdown {
    /// 基礎控除。
    pub basic: Yen,
    /// 社会保険料控除。
    pub social_insurance: Yen,
    /// 小規模企業共済等掛金控除。
    pub small_business_mutual_aid: Yen,
    /// 生命保険料控除。
    pub life_insurance: Yen,
    /// 地震保険料控除。
    pub earthquake: Yen,
    /// 医療費控除。
    pub medical: Yen,
    /// 寄附金控除（所得税）。
    pub donation: Yen,
    /// その他の所得控除。
    pub other: Yen,
    /// 所得控除の合計。
    pub total: Yen,
}

/// 所得税計算の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaxCalculationResult {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 年分の表示名（例: `"令和7年分"`）。
    pub rules_label: &'static str,
    /// 所得の内訳。
    pub income: IncomeBreakdown,
    /// 所得控除の内訳。
    pub deductions: DeductionBreakdown,
    /// 課税所得（1,000 円未満切捨て後）。
    pub taxable_income: Yen,
    /// 適用した限界税率（百分率）。課税所得 0 なら 0。
    pub marginal_rate_percent: u8,
    /// 基準所得税額。
    pub base_income_tax: Yen,
    /// 復興特別所得税額。
    pub reconstruction_tax: Yen,
    /// 所得税及び復興特別所得税の額（100 円未満切捨て）。
    pub total_tax: Yen,
    /// 源泉徴収税額。
    pub withholding_tax: Yen,
    /// 申告納税額（正 = 納付、負 = 還付）。
    pub filing_tax: Yen,
    /// 計算に使った出典。
    pub sources: Vec<SourceRef>,
    /// 適用した前提。
    pub assumptions: Vec<String>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blue_deduction_amounts() {
        assert_eq!(BlueDeduction::None.amount(), Yen::ZERO);
        assert_eq!(BlueDeduction::TenMan.amount(), Yen::new(100_000));
        assert_eq!(BlueDeduction::FiftyFiveMan.amount(), Yen::new(550_000));
        assert_eq!(BlueDeduction::SixtyFiveMan.amount(), Yen::new(650_000));
    }

    #[test]
    fn blue_deduction_serde_is_snake_case() {
        let json = serde_json::to_string(&BlueDeduction::SixtyFiveMan).unwrap();
        assert_eq!(json, "\"sixty_five_man\"");
        let back: BlueDeduction = serde_json::from_str("\"fifty_five_man\"").unwrap();
        assert_eq!(back, BlueDeduction::FiftyFiveMan);
    }

    #[test]
    fn medical_method_serde_is_snake_case() {
        let json = serde_json::to_string(&MedicalMethod::SelfMedication).unwrap();
        assert_eq!(json, "\"self_medication\"");
    }

    #[test]
    fn medical_expense_zero_has_no_expense() {
        let input = MedicalExpenseInput::zero();
        assert_eq!(input.expenses, Yen::ZERO);
        assert_eq!(input.reimbursed, Yen::ZERO);
        assert_eq!(input.self_medication_expenses, Yen::ZERO);
        assert!(!input.self_medication_eligible);
        assert_eq!(input.method, MedicalMethod::Auto);
    }
}
