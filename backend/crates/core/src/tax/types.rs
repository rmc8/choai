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

/// 住民税の区分。外国税額控除の地方税の控除限度額の按分に使う（No.1240）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LocalTaxResidence {
    /// 指定都市以外の区域内に住所（道府県民税 12%・市町村民税 18%）。
    #[default]
    NonDesignatedCity,
    /// 指定都市の区域内に住所（道府県民税 6%・市町村民税 24%）。
    DesignatedCity,
    /// 申告年分の翌年 1 月 1 日に国内に住所がない（地方税の控除限度額 0）。
    OverseasOnNextJanuaryFirst,
}

impl LocalTaxResidence {
    /// 地方税の控除限度額に乗じる道府県民税の率（百分率）。
    #[must_use]
    pub const fn prefectural_percent(self) -> i64 {
        match self {
            Self::NonDesignatedCity => 12,
            Self::DesignatedCity => 6,
            Self::OverseasOnNextJanuaryFirst => 0,
        }
    }

    /// 地方税の控除限度額に乗じる市町村民税の率（百分率）。
    #[must_use]
    pub const fn municipal_percent(self) -> i64 {
        match self {
            Self::NonDesignatedCity => 18,
            Self::DesignatedCity => 24,
            Self::OverseasOnNextJanuaryFirst => 0,
        }
    }
}

/// 総合課税を選択した配当所得の内訳（円、0 以上）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneralDividendIncome {
    /// 国内株式の剰余金配当等（配当控除 10% / 5%）。
    pub domestic_stock: Yen,
    /// 証券投資信託の収益の分配（配当控除 5% / 2.5%）。
    pub fund_distribution: Yen,
    /// 外国法人の配当等（配当控除なし）。
    pub foreign: Yen,
}

impl Default for GeneralDividendIncome {
    fn default() -> Self {
        Self {
            domestic_stock: Yen::ZERO,
            fund_distribution: Yen::ZERO,
            foreign: Yen::ZERO,
        }
    }
}

impl GeneralDividendIncome {
    /// 総合課税配当所得の合計。
    ///
    /// # Errors
    ///
    /// 合計が `i64` の範囲を超えたとき。
    pub fn total(self) -> Result<Yen, crate::KernelError> {
        Yen::checked_sum([self.domestic_stock, self.fund_distribution, self.foreign])
    }
}

/// 2a/2b の計算結果から作る、所得税全体への接続サマリー。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecuritiesTaxSummary {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 給与収入に加算する RSU の給与算入額（源泉徴収票の支払金額に含まれない分）。
    pub rsu_salary_revenue: Yen,
    /// 総合課税の配当所得の内訳。
    pub general_dividends: GeneralDividendIncome,
    /// 申告分離課税の譲渡所得等（繰越控除前。負なら損失）。
    pub separate_listed_gain_before: Yen,
    /// 申告分離課税の譲渡所得等（繰越控除後。負なら翌年へ繰越）。
    pub separate_listed_gain_after: Yen,
    /// 申告分離課税の配当所得等（繰越控除前）。
    pub separate_dividend_before: Yen,
    /// 申告分離課税の配当所得等（繰越控除後）。
    pub separate_dividend_after: Yen,
    /// 申告分離課税の利子所得等（繰越控除前）。
    pub separate_interest_before: Yen,
    /// 申告分離課税の利子所得等（繰越控除後）。
    pub separate_interest_after: Yen,
    /// 申告対象の源泉徴収税額（所得税及び復興特別所得税。譲渡 + 配当等・利子等）。
    pub reported_withholding_tax: Yen,
    /// 申告対象の外国源泉税額（円換算。配当等・利子等）。
    pub foreign_tax_paid: Yen,
    /// 証券記録から算定した国外所得金額（外国上場株式等の申告対象配当・譲渡所得等）。
    pub foreign_source_income: Yen,
}

/// 前年以前 3 年内の外国税額控除の繰越残高（年単位）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignTaxCarryover {
    /// 残高が生じた年分（西暦）。
    pub year: TaxYear,
    /// 控除限度超過額（0 以上）。
    pub excess: Yen,
    /// 所得税の控除余裕額（0 以上）。
    pub income_margin: Yen,
    /// 道府県民税の控除余裕額（0 以上）。
    pub prefectural_margin: Yen,
    /// 市町村民税の控除余裕額（0 以上）。
    pub municipal_margin: Yen,
}

impl ForeignTaxCarryover {
    /// 4 項目がすべて 0 か。
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.excess == Yen::ZERO
            && self.income_margin == Yen::ZERO
            && self.prefectural_margin == Yen::ZERO
            && self.municipal_margin == Yen::ZERO
    }
}

/// 繰越控除で実際に控除した年別・税目別の額。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CarryoverUsed {
    /// 充当元の年分。
    pub year: TaxYear,
    /// 所得税から追加控除した額。
    pub income_tax: Yen,
    /// 道府県民税から追加控除した額。
    pub prefectural_tax: Yen,
    /// 市町村民税から追加控除した額。
    pub municipal_tax: Yen,
}

/// 外国税額控除の追加入力（証券から自動算定できない部分）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForeignTaxCreditExtra {
    /// RSU のうち国外源泉に係る給与所得（調整国外所得金額に算入）。
    pub rsu_foreign_income: Yen,
    /// RSU の外国源泉税のうち国外源泉部分（円換算。0 以上）。
    pub rsu_foreign_tax_paid: Yen,
    /// 住民税の区分（地方税の控除限度額の按分。未指定は指定都市以外）。
    pub local_tax_residence: LocalTaxResidence,
}

impl Default for ForeignTaxCreditExtra {
    fn default() -> Self {
        Self {
            rsu_foreign_income: Yen::ZERO,
            rsu_foreign_tax_paid: Yen::ZERO,
            local_tax_residence: LocalTaxResidence::default(),
        }
    }
}

/// 外国税額控除の入力。DB に依存しない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignTaxCreditInput<'a> {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// その年分の所得税の額（配当控除等の税額控除後、外国税額控除前）。
    pub income_tax_before_credit: Yen,
    /// その年分の復興特別所得税の額。
    pub reconstruction_tax_before_credit: Yen,
    /// その年分の所得総額（各種繰越控除前）。
    pub total_income_amount: Yen,
    /// その年分の国外所得金額（所得総額上限は内部で適用）。
    pub foreign_income: Yen,
    /// その年分の控除対象外国所得税額。
    pub foreign_tax_paid: Yen,
    /// 住民税の区分。
    pub local_tax_residence: LocalTaxResidence,
    /// 前年以前 3 年内の繰越残高。
    pub carryovers: &'a [ForeignTaxCarryover],
}

/// 外国税額控除の結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ForeignTaxCreditResult {
    /// 調整国外所得金額（所得総額上限適用後）。
    pub adjusted_foreign_income: Yen,
    /// 所得税の控除限度額。
    pub income_tax_limit: Yen,
    /// 復興特別所得税の控除限度額。
    pub reconstruction_tax_limit: Yen,
    /// 道府県民税の控除限度額。
    pub prefectural_tax_limit: Yen,
    /// 市町村民税の控除限度額。
    pub municipal_tax_limit: Yen,
    /// 地方税の控除限度額（道府県 + 市町村）。
    pub local_tax_limit: Yen,
    /// 当年の外国税を所得税から控除した額。
    pub income_tax_credit: Yen,
    /// 当年の外国税を復興特別所得税から控除した額。
    pub reconstruction_tax_credit: Yen,
    /// 当年の外国税を道府県民税から控除した額。
    pub prefectural_tax_credit: Yen,
    /// 当年の外国税を市町村民税から控除した額。
    pub municipal_tax_credit: Yen,
    /// 繰越から所得税に追加控除した額。
    pub carried_income_tax_credit: Yen,
    /// 繰越から道府県民税に追加控除した額。
    pub carried_prefectural_tax_credit: Yen,
    /// 繰越から市町村民税に追加控除した額。
    pub carried_municipal_tax_credit: Yen,
    /// 当年分の控除限度超過額（翌年へ繰越す残額）。
    pub excess_current_year: Yen,
    /// 当年分の所得税の控除余裕額（翌年へ繰越す残額）。
    pub income_margin_current_year: Yen,
    /// 当年分の道府県民税の控除余裕額（翌年へ繰越す残額）。
    pub prefectural_margin_current_year: Yen,
    /// 当年分の市町村民税の控除余裕額（翌年へ繰越す残額）。
    pub municipal_margin_current_year: Yen,
    /// 繰越控除で実際に控除した年別の額。
    pub carryover_used: Vec<CarryoverUsed>,
    /// 翌年へ引き継ぐ繰越残高。
    pub carryover_out: Vec<ForeignTaxCarryover>,
    /// 前提。
    pub assumptions: Vec<String>,
    /// 出典。
    pub sources: Vec<SourceRef>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

impl ForeignTaxCreditResult {
    /// 外国税額控除を適用しない（限度額・控除額とも 0）結果。
    #[must_use]
    pub fn zero(tax_year: TaxYear) -> Self {
        let _ = tax_year;
        Self {
            adjusted_foreign_income: Yen::ZERO,
            income_tax_limit: Yen::ZERO,
            reconstruction_tax_limit: Yen::ZERO,
            prefectural_tax_limit: Yen::ZERO,
            municipal_tax_limit: Yen::ZERO,
            local_tax_limit: Yen::ZERO,
            income_tax_credit: Yen::ZERO,
            reconstruction_tax_credit: Yen::ZERO,
            prefectural_tax_credit: Yen::ZERO,
            municipal_tax_credit: Yen::ZERO,
            carried_income_tax_credit: Yen::ZERO,
            carried_prefectural_tax_credit: Yen::ZERO,
            carried_municipal_tax_credit: Yen::ZERO,
            excess_current_year: Yen::ZERO,
            income_margin_current_year: Yen::ZERO,
            prefectural_margin_current_year: Yen::ZERO,
            municipal_margin_current_year: Yen::ZERO,
            carryover_used: Vec::new(),
            carryover_out: Vec::new(),
            assumptions: Vec::new(),
            sources: Vec::new(),
            disclaimer: "",
        }
    }

    /// 所得税から控除する合計（当年 + 繰越）。
    ///
    /// # Errors
    ///
    /// 合計が `i64` の範囲を超えたとき。
    pub fn total_income_tax_credit(&self) -> Result<Yen, crate::KernelError> {
        Yen::checked_sum([self.income_tax_credit, self.carried_income_tax_credit])
    }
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
    /// 基準所得税額（税額控除後・外国税額控除前）。
    pub base_income_tax: Yen,
    /// 復興特別所得税額（基準所得税額 × 2.1%、1 円未満切捨て）。
    pub reconstruction_tax: Yen,
    /// 所得税及び復興特別所得税の額（外国税額控除後、100 円未満切捨て）。
    pub total_tax: Yen,
    /// 源泉徴収税額。
    pub withholding_tax: Yen,
    /// 申告納税額（正 = 納付、負 = 還付）。
    pub filing_tax: Yen,
    /// 総合課税の配当所得（接続時のみ。未接続は 0）。
    pub general_dividends: GeneralDividendIncome,
    /// 総合課税分の所得税（速算表による。税額控除前）。
    pub comprehensive_income_tax: Yen,
    /// 分離課税分の所得税（課税標準 × 15%）。
    pub separate_income_tax: Yen,
    /// 配当控除（算出所得税額を限度とする）。
    pub dividend_credit: Yen,
    /// 申告分離課税の課税標準（1,000 円未満切捨て）。
    pub separate_taxable_base: Yen,
    /// 外国税額控除の結果。
    pub foreign_tax_credit: ForeignTaxCreditResult,
    /// 申告納税額の計算に使った源泉徴収税額の合計。
    pub total_withholding_tax: Yen,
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
