use crate::tax::TaxError;
use crate::{SourceRef, TaxYear, Yen};

/// 給与所得の計算式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SalaryRule {
    /// 0 円。
    Zero,
    /// `収入 − amount`。
    RevenueMinus(Yen),
    /// `floor(収入 / 4,000) * 4,000 * numerator / denominator − subtract`。
    Floor4000Rate {
        numerator: i64,
        denominator: i64,
        subtract: Yen,
    },
    /// `収入 * numerator / denominator − subtract`。
    RevenueRate {
        numerator: i64,
        denominator: i64,
        subtract: Yen,
    },
    /// 固定額。
    Flat(Yen),
}

/// 給与収入の段階と計算式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SalaryBracket {
    /// この額以下で適用する。`None` は上限なし。
    pub up_to: Option<Yen>,
    /// 適用する計算式。
    pub rule: SalaryRule,
}

/// 基礎控除の段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BasicDeductionTier {
    /// 合計所得金額の上限。`None` は上限なし。
    pub up_to: Option<Yen>,
    /// 控除額。
    pub value: Yen,
}

/// 生命保険料控除の段階。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LifeInsuranceTier {
    /// 支払額の上限。
    pub up_to: Yen,
    /// 支払額の除数。
    pub divisor: i64,
    /// 除数で割った額に加える額。
    pub add: Yen,
}

/// 生命保険料控除の年分共通の率表。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LifeInsuranceRules {
    /// 一般生命保険料（新契約）の段階。
    pub general_new: &'static [LifeInsuranceTier],
    /// 一般生命保険料（新契約）の上限。
    pub general_new_cap: Yen,
    /// 一般生命保険料（旧契約）の段階。
    pub general_old: &'static [LifeInsuranceTier],
    /// 一般生命保険料（旧契約）の上限。
    pub general_old_cap: Yen,
    /// 介護医療保険料の段階（新契約のみ）。
    pub medical_care: &'static [LifeInsuranceTier],
    /// 介護医療保険料の上限。
    pub medical_care_cap: Yen,
    /// 個人年金保険料（新契約）の段階。
    pub pension_new: &'static [LifeInsuranceTier],
    /// 個人年金保険料（新契約）の上限。
    pub pension_new_cap: Yen,
    /// 個人年金保険料（旧契約）の段階。
    pub pension_old: &'static [LifeInsuranceTier],
    /// 個人年金保険料（旧契約）の上限。
    pub pension_old_cap: Yen,
    /// 一般・個人年金の新旧合算上限（通常）。
    pub combined_cap: Yen,
    /// 3 区分の合計上限。
    pub total_cap: Yen,
}

/// 令和8年分の生命保険料控除の子育て特例。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ChildcareSpecialRules {
    /// 一般生命保険料（新契約）の段階（特例）。
    pub general_new: &'static [LifeInsuranceTier],
    /// 一般生命保険料（新契約）の上限（特例）。
    pub general_new_cap: Yen,
    /// 一般生命保険料の新旧合算上限（特例）。
    pub combined_cap: Yen,
}

/// 所得税の速算表の 1 行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TaxBracket {
    /// 課税所得の上限。`None` は上限なし。
    pub up_to: Option<Yen>,
    /// 税率（百分率）。
    pub rate_percent: u8,
    /// 控除額。
    pub deduction: Yen,
}

/// 年分ごとの定数と計算メソッド。
///
/// 定数は非公開で、参照はメソッド経由で行う。対応年分は [`TaxRules::for_year`] を参照。
#[derive(Debug)]
pub struct TaxRules {
    pub(crate) tax_year: TaxYear,
    pub(crate) label: &'static str,
    pub(crate) sources: &'static [SourceRef],
    pub(crate) salary_brackets: &'static [SalaryBracket],
    pub(crate) income_adjustment_threshold: Yen,
    pub(crate) income_adjustment_cap: Yen,
    pub(crate) income_adjustment_rate_percent: i64,
    pub(crate) basic_deduction_tiers: &'static [BasicDeductionTier],
    pub(crate) life_insurance: LifeInsuranceRules,
    pub(crate) childcare_special: Option<ChildcareSpecialRules>,
    pub(crate) tax_brackets: &'static [TaxBracket],
    pub(crate) reconstruction_numerator: i64,
    pub(crate) reconstruction_denominator: i64,
}

impl TaxRules {
    /// 対応年分の定数を返す。
    ///
    /// # Errors
    ///
    /// 2025（令和7年分）・2026（令和8年分）以外の年分は [`TaxError::UnsupportedTaxYear`]。
    pub fn for_year(year: TaxYear) -> Result<&'static Self, TaxError> {
        match year.year() {
            2025 => Ok(&crate::tax::reiwa7::RULES),
            2026 => Ok(&crate::tax::reiwa8::RULES),
            other => Err(TaxError::UnsupportedTaxYear(other)),
        }
    }

    /// 対象年分。
    #[must_use]
    pub const fn tax_year(&self) -> TaxYear {
        self.tax_year
    }

    /// 年分の表示名（`"令和7年分"` / `"令和8年分"`）。
    #[must_use]
    pub const fn label(&self) -> &'static str {
        self.label
    }

    /// この年分の定数の出典。
    #[must_use]
    pub const fn sources(&self) -> &'static [SourceRef] {
        self.sources
    }

    /// 課税所得に適用する速算表の行。
    #[must_use]
    pub(crate) fn bracket_for(&self, taxable_income: Yen) -> TaxBracket {
        let fallback = TaxBracket {
            up_to: None,
            rate_percent: 0,
            deduction: Yen::ZERO,
        };
        let mut selected = fallback;
        for bracket in self.tax_brackets {
            selected = *bracket;
            if bracket.up_to.is_none_or(|limit| taxable_income <= limit) {
                break;
            }
        }
        selected
    }
}

/// 年分ごとの [`TaxRules`] を返す。
///
/// # Errors
///
/// 2025（令和7年分）・2026（令和8年分）以外の年分は [`TaxError::UnsupportedTaxYear`]。
pub fn rules_for(year: TaxYear) -> Result<&'static TaxRules, TaxError> {
    TaxRules::for_year(year)
}

/// 令和7年分・令和8年分で共通の所得税の速算表（国税庁 No.2260）。
pub(crate) static TAX_BRACKETS: &[TaxBracket] = &[
    TaxBracket {
        up_to: Some(Yen::new(1_949_000)),
        rate_percent: 5,
        deduction: Yen::ZERO,
    },
    TaxBracket {
        up_to: Some(Yen::new(3_299_000)),
        rate_percent: 10,
        deduction: Yen::new(97_500),
    },
    TaxBracket {
        up_to: Some(Yen::new(6_949_000)),
        rate_percent: 20,
        deduction: Yen::new(427_500),
    },
    TaxBracket {
        up_to: Some(Yen::new(8_999_000)),
        rate_percent: 23,
        deduction: Yen::new(636_000),
    },
    TaxBracket {
        up_to: Some(Yen::new(17_999_000)),
        rate_percent: 33,
        deduction: Yen::new(1_536_000),
    },
    TaxBracket {
        up_to: Some(Yen::new(39_999_000)),
        rate_percent: 40,
        deduction: Yen::new(2_796_000),
    },
    TaxBracket {
        up_to: None,
        rate_percent: 45,
        deduction: Yen::new(4_796_000),
    },
];

/// 生命保険料控除の新契約（一般・介護医療・個人年金）の段階。
pub(crate) static LIFE_NEW_TIERS: &[LifeInsuranceTier] = &[
    LifeInsuranceTier {
        up_to: Yen::new(20_000),
        divisor: 1,
        add: Yen::ZERO,
    },
    LifeInsuranceTier {
        up_to: Yen::new(40_000),
        divisor: 2,
        add: Yen::new(10_000),
    },
    LifeInsuranceTier {
        up_to: Yen::new(80_000),
        divisor: 4,
        add: Yen::new(20_000),
    },
];

/// 生命保険料控除の旧契約（一般・個人年金）の段階。
pub(crate) static LIFE_OLD_TIERS: &[LifeInsuranceTier] = &[
    LifeInsuranceTier {
        up_to: Yen::new(25_000),
        divisor: 1,
        add: Yen::ZERO,
    },
    LifeInsuranceTier {
        up_to: Yen::new(50_000),
        divisor: 2,
        add: Yen::new(12_500),
    },
    LifeInsuranceTier {
        up_to: Yen::new(100_000),
        divisor: 4,
        add: Yen::new(25_000),
    },
];

/// 令和7年分・令和8年分で共通の生命保険料控除の率表。
pub(crate) const LIFE_INSURANCE: LifeInsuranceRules = LifeInsuranceRules {
    general_new: LIFE_NEW_TIERS,
    general_new_cap: Yen::new(40_000),
    general_old: LIFE_OLD_TIERS,
    general_old_cap: Yen::new(50_000),
    medical_care: LIFE_NEW_TIERS,
    medical_care_cap: Yen::new(40_000),
    pension_new: LIFE_NEW_TIERS,
    pension_new_cap: Yen::new(40_000),
    pension_old: LIFE_OLD_TIERS,
    pension_old_cap: Yen::new(50_000),
    combined_cap: Yen::new(40_000),
    total_cap: Yen::new(120_000),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn for_year_accepts_only_supported_years() {
        assert!(TaxRules::for_year(TaxYear::new(2025).unwrap()).is_ok());
        assert!(TaxRules::for_year(TaxYear::new(2026).unwrap()).is_ok());
        for year in [2024, 2027] {
            assert_eq!(
                TaxRules::for_year(TaxYear::new(year).unwrap()).unwrap_err(),
                TaxError::UnsupportedTaxYear(year)
            );
        }
    }

    #[test]
    fn rules_for_matches_for_year() {
        let year = TaxYear::new(2025).unwrap();
        assert_eq!(
            rules_for(year).unwrap().tax_year(),
            TaxRules::for_year(year).unwrap().tax_year()
        );
    }

    #[test]
    fn tax_brackets_apply_at_boundaries() {
        for year in [2025, 2026] {
            let rules = TaxRules::for_year(TaxYear::new(year).unwrap()).unwrap();
            let cases = [
                (1_000, 5, 0),
                (1_949_000, 5, 0),
                (1_950_000, 10, 97_500),
                (3_299_000, 10, 97_500),
                (3_300_000, 20, 427_500),
                (6_949_000, 20, 427_500),
                (6_950_000, 23, 636_000),
                (8_999_000, 23, 636_000),
                (9_000_000, 33, 1_536_000),
                (17_999_000, 33, 1_536_000),
                (18_000_000, 40, 2_796_000),
                (39_999_000, 40, 2_796_000),
                (40_000_000, 45, 4_796_000),
            ];
            for (income, rate, deduction) in cases {
                let bracket = rules.bracket_for(Yen::new(income));
                assert_eq!(bracket.rate_percent, rate, "year {year} income {income}");
                assert_eq!(
                    bracket.deduction,
                    Yen::new(deduction),
                    "year {year} income {income}"
                );
            }
        }
    }

    #[test]
    fn sources_are_non_empty_and_checked() {
        for year in [2025, 2026] {
            let sources = TaxRules::for_year(TaxYear::new(year).unwrap())
                .unwrap()
                .sources();
            assert_ne!(sources.len(), 0);
            for source in sources {
                assert_ne!(source.law, "");
                assert!(source.url.starts_with("https://"));
                assert_eq!(source.checked, "2026-12-24");
            }
        }
    }
}
