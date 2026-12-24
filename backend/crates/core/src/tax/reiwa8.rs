use crate::tax::rules::{
    BasicDeductionTier, ChildcareSpecialRules, LIFE_INSURANCE, LifeInsuranceTier, SalaryBracket,
    SalaryRule, TAX_BRACKETS, TaxRules,
};
use crate::{SourceRef, TaxYear, Yen};

const CHECKED: &str = "2026-12-24";

/// 令和8年分（2026）の給与所得の段階（国税庁 No.1410、令和8年度税制改正）。
static SALARY_BRACKETS: &[SalaryBracket] = &[
    SalaryBracket {
        up_to: Some(Yen::new(740_999)),
        rule: SalaryRule::Zero,
    },
    SalaryBracket {
        up_to: Some(Yen::new(2_190_999)),
        rule: SalaryRule::RevenueMinus(Yen::new(740_000)),
    },
    SalaryBracket {
        up_to: Some(Yen::new(2_192_999)),
        rule: SalaryRule::Flat(Yen::new(1_451_000)),
    },
    SalaryBracket {
        up_to: Some(Yen::new(2_195_999)),
        rule: SalaryRule::Flat(Yen::new(1_453_000)),
    },
    SalaryBracket {
        up_to: Some(Yen::new(2_199_999)),
        rule: SalaryRule::Flat(Yen::new(1_456_000)),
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

/// 令和8年分（2026）の基礎控除（令和8年度税制改正）。
static BASIC_DEDUCTION_TIERS: &[BasicDeductionTier] = &[
    BasicDeductionTier {
        up_to: Some(Yen::new(4_890_000)),
        value: Yen::new(1_040_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(6_550_000)),
        value: Yen::new(670_000),
    },
    BasicDeductionTier {
        up_to: Some(Yen::new(23_500_000)),
        value: Yen::new(620_000),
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

/// 令和8年分の生命保険料控除の子育て特例の一般生命保険料（新契約）の段階。
static CHILDCARE_GENERAL_NEW_TIERS: &[LifeInsuranceTier] = &[
    LifeInsuranceTier {
        up_to: Yen::new(30_000),
        divisor: 1,
        add: Yen::ZERO,
    },
    LifeInsuranceTier {
        up_to: Yen::new(60_000),
        divisor: 2,
        add: Yen::new(15_000),
    },
    LifeInsuranceTier {
        up_to: Yen::new(120_000),
        divisor: 4,
        add: Yen::new(30_000),
    },
];

/// 令和8年分の生命保険料控除の子育て特例。
const CHILDCARE_SPECIAL: ChildcareSpecialRules = ChildcareSpecialRules {
    general_new: CHILDCARE_GENERAL_NEW_TIERS,
    general_new_cap: Yen::new(60_000),
    combined_cap: Yen::new(60_000),
};

/// 令和8年分（2026）の出典。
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
        law: "令和8年度税制改正による所得税の基礎控除の引上げ等について",
        url: "https://www.nta.go.jp/users/gensen/2026kiso/index.htm",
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

/// 令和8年分（2026）の定数。
pub(crate) static RULES: TaxRules = TaxRules {
    tax_year: TaxYear::new_const(2026),
    label: "令和8年分",
    sources: SOURCES,
    salary_brackets: SALARY_BRACKETS,
    income_adjustment_threshold: Yen::new(8_500_000),
    income_adjustment_cap: Yen::new(10_000_000),
    income_adjustment_rate_percent: 10,
    basic_deduction_tiers: BASIC_DEDUCTION_TIERS,
    life_insurance: LIFE_INSURANCE,
    childcare_special: Some(CHILDCARE_SPECIAL),
    tax_brackets: TAX_BRACKETS,
    reconstruction_numerator: 21,
    reconstruction_denominator: 1_000,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_construct_with_expected_year() {
        assert_eq!(RULES.tax_year().year(), 2026);
        assert_eq!(RULES.label(), "令和8年分");
    }

    #[test]
    fn childcare_special_is_present() {
        let special = RULES
            .childcare_special
            .expect("令和8年分は子育て特例を持つ");
        assert_eq!(special.general_new_cap, Yen::new(60_000));
        assert_eq!(special.combined_cap, Yen::new(60_000));
    }
}
