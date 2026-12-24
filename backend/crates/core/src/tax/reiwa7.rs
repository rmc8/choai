use crate::tax::rules::{
    BasicDeductionTier, LIFE_INSURANCE, SalaryBracket, SalaryRule, TAX_BRACKETS, TaxRules,
};
use crate::{SourceRef, TaxYear, Yen};

const CHECKED: &str = "2026-12-24";

/// 令和7年分（2025）の給与所得の段階（国税庁 No.1410）。
static SALARY_BRACKETS: &[SalaryBracket] = &[
    SalaryBracket {
        up_to: Some(Yen::new(650_999)),
        rule: SalaryRule::Zero,
    },
    SalaryBracket {
        up_to: Some(Yen::new(1_900_000)),
        rule: SalaryRule::RevenueMinus(Yen::new(650_000)),
    },
    SalaryBracket {
        up_to: Some(Yen::new(3_600_000)),
        rule: SalaryRule::Floor4000Rate {
            numerator: 70,
            denominator: 100,
            subtract: Yen::new(80_000),
        },
    },
    SalaryBracket {
        up_to: Some(Yen::new(6_600_000)),
        rule: SalaryRule::Floor4000Rate {
            numerator: 80,
            denominator: 100,
            subtract: Yen::new(440_000),
        },
    },
    SalaryBracket {
        up_to: Some(Yen::new(8_500_000)),
        rule: SalaryRule::RevenueRate {
            numerator: 90,
            denominator: 100,
            subtract: Yen::new(1_100_000),
        },
    },
    SalaryBracket {
        up_to: None,
        rule: SalaryRule::RevenueMinus(Yen::new(1_950_000)),
    },
];

/// 令和7年分（2025）の基礎控除（国税庁 No.1199）。
static BASIC_DEDUCTION_TIERS: &[BasicDeductionTier] = &[
    BasicDeductionTier {
        up_to: Some(Yen::new(1_320_000)),
        value: Yen::new(950_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(3_360_000)),
        value: Yen::new(880_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(4_890_000)),
        value: Yen::new(680_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(6_550_000)),
        value: Yen::new(630_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(23_500_000)),
        value: Yen::new(580_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(24_000_000)),
        value: Yen::new(480_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(24_500_000)),
        value: Yen::new(320_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(25_000_000)),
        value: Yen::new(160_000),
    },
    BasicDeductionTier {
        up_to: None,
        value: Yen::ZERO,
    },
];

/// 令和7年分（2025）の出典。
static SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "国税庁 No.2260 所得税の税率",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/2260.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1199 基礎控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1199.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1410 給与所得控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1410.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1411 所得金額調整控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1411.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.2072 青色申告特別控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/2072.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1130 社会保険料控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1130.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1135 小規模企業共済等掛金控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1135.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1140 生命保険料控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1140.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1145 地震保険料控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1145.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1120 医療費控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1120.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1129 セルフメディケーション税制",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1129.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税庁 No.1155 ふるさと納税（寄附金控除）",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1155.htm",
        checked: CHECKED,
    },
    SourceRef {
        law: "復興財源確保法第13条（復興特別所得税）",
        url: "https://laws.e-gov.go.jp/law/423AC0000000117",
        checked: CHECKED,
    },
    SourceRef {
        law: "国税通則法第119条（100円未満切捨て）",
        url: "https://laws.e-gov.go.jp/law/337AC0000000066",
        checked: CHECKED,
    },
];

/// 令和7年分（2025）の定数。
pub(crate) static RULES: TaxRules = TaxRules {
    tax_year: TaxYear::new_const(2025),
    label: "令和7年分",
    sources: SOURCES,
    salary_brackets: SALARY_BRACKETS,
    income_adjustment_threshold: Yen::new(8_500_000),
    income_adjustment_cap: Yen::new(10_000_000),
    income_adjustment_rate_percent: 10,
    basic_deduction_tiers: BASIC_DEDUCTION_TIERS,
    life_insurance: LIFE_INSURANCE,
    childcare_special: None,
    tax_brackets: TAX_BRACKETS,
    reconstruction_numerator: 21,
    reconstruction_denominator: 1_000,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tax::rules::ChildcareSpecialRules;

    #[test]
    fn rules_construct_with_expected_year() {
        assert_eq!(RULES.tax_year().year(), 2025);
        assert_eq!(RULES.label(), "令和7年分");
    }

    #[test]
    fn childcare_special_is_absent() {
        // 令和7年分には子育て特例がない。
        let none: Option<ChildcareSpecialRules> = RULES.childcare_special;
        assert!(none.is_none());
    }
}
