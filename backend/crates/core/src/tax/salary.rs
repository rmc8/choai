use crate::{KernelError, Yen, floor_to, mul_div_ceil, mul_div_floor};

use crate::tax::TaxError;
use crate::tax::rules::{SalaryRule, TaxRules};

impl TaxRules {
    /// 給与収入から給与所得を計算する（所得金額調整控除は含まない）。
    ///
    /// 国税庁 No.1410 の速算表に従う。4,000 円単位の切捨てと、乗算の小数部の
    /// 1 円未満切捨てを行う。結果は 0 以上。
    ///
    /// # Errors
    ///
    /// - `revenue` が負のとき [`TaxError::NegativeAmount`]
    /// - 計算結果が `i64` の範囲を超えたとき [`TaxError::Kernel`]
    pub fn salary_income(&self, revenue: Yen) -> Result<Yen, TaxError> {
        if revenue < Yen::ZERO {
            return Err(TaxError::NegativeAmount {
                field: "salary_revenue",
                value: revenue,
            });
        }
        for bracket in self.salary_brackets {
            if bracket.up_to.is_none_or(|limit| revenue <= limit) {
                return apply_salary_rule(bracket.rule, revenue).map_err(TaxError::from);
            }
        }
        Ok(Yen::ZERO)
    }

    /// 所得金額調整控除を計算する（国税庁 No.1411）。
    ///
    /// 給与収入が 850 万円を超えるとき、`min(給与収入, 1,000 万円) − 850 万円` の
    /// 10%（1 円未満切上げ）を返す。850 万円以下は 0 円。
    ///
    /// # Errors
    ///
    /// - `revenue` が負のとき [`TaxError::NegativeAmount`]
    /// - 計算結果が `i64` の範囲を超えたとき [`TaxError::Kernel`]
    pub fn income_adjustment(&self, revenue: Yen) -> Result<Yen, TaxError> {
        if revenue < Yen::ZERO {
            return Err(TaxError::NegativeAmount {
                field: "salary_revenue",
                value: revenue,
            });
        }
        if revenue <= self.income_adjustment_threshold {
            return Ok(Yen::ZERO);
        }
        let capped = revenue.min(self.income_adjustment_cap);
        let excess = capped.checked_sub(self.income_adjustment_threshold)?;
        let adjustment = mul_div_ceil(excess, self.income_adjustment_rate_percent, 100)?;
        Ok(adjustment)
    }
}

/// 1 行の給与所得の計算式を適用し、0 以上に丸める。
fn apply_salary_rule(rule: SalaryRule, revenue: Yen) -> Result<Yen, KernelError> {
    let value = match rule {
        SalaryRule::Zero => Yen::ZERO,
        SalaryRule::Flat(amount) => amount,
        SalaryRule::RevenueMinus(subtract) => revenue.checked_sub(subtract)?,
        SalaryRule::Floor4000Rate {
            numerator,
            denominator,
            subtract,
        } => {
            let base = floor_to(revenue, 4_000)?;
            mul_div_floor(base, numerator, denominator)?.checked_sub(subtract)?
        }
        SalaryRule::RevenueRate {
            numerator,
            denominator,
            subtract,
        } => mul_div_floor(revenue, numerator, denominator)?.checked_sub(subtract)?,
    };
    Ok(value.max(Yen::ZERO))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TaxYear;

    fn rules(year: i32) -> &'static TaxRules {
        TaxRules::for_year(TaxYear::new(year).unwrap()).unwrap()
    }

    #[test]
    fn reiwa7_salary_boundaries() {
        let rules = rules(2025);
        let cases = [
            (0, 0),
            (650_999, 0),
            (651_000, 1_000),
            (1_900_000, 1_250_000),
            (1_900_001, 1_250_000),
            (3_600_000, 2_440_000),
            (3_600_001, 2_440_000),
            (6_600_000, 4_840_000),
            (6_600_001, 4_840_000),
            (8_500_000, 6_550_000),
            (8_500_001, 6_550_001),
            (10_000_000, 8_050_000),
        ];
        for (revenue, expected) in cases {
            assert_eq!(
                rules.salary_income(Yen::new(revenue)).unwrap(),
                Yen::new(expected),
                "revenue {revenue}"
            );
        }
    }

    #[test]
    fn reiwa8_salary_boundaries() {
        let rules = rules(2026);
        let cases = [
            (0, 0),
            (650_999, 0),
            (651_000, 0),
            (740_999, 0),
            (741_000, 1_000),
            (1_900_000, 1_160_000),
            (2_190_999, 1_450_999),
            (2_191_000, 1_451_000),
            (2_192_999, 1_451_000),
            (2_193_000, 1_453_000),
            (2_195_999, 1_453_000),
            (2_196_000, 1_456_000),
            (2_199_999, 1_456_000),
            (2_200_000, 1_460_000),
            (3_600_000, 2_440_000),
            (6_600_000, 4_840_000),
            (8_500_000, 6_550_000),
        ];
        for (revenue, expected) in cases {
            assert_eq!(
                rules.salary_income(Yen::new(revenue)).unwrap(),
                Yen::new(expected),
                "revenue {revenue}"
            );
        }
    }

    #[test]
    fn salary_income_rejects_negative() {
        let err = rules(2025).salary_income(Yen::new(-1)).unwrap_err();
        assert_eq!(
            err,
            TaxError::NegativeAmount {
                field: "salary_revenue",
                value: Yen::new(-1)
            }
        );
    }

    #[test]
    fn income_adjustment_boundaries() {
        for year in [2025, 2026] {
            let rules = rules(year);
            let cases = [
                (8_500_000, 0),
                (8_500_001, 1),
                (8_600_000, 10_000),
                (10_000_000, 150_000),
                (10_000_001, 150_000),
                (99_999_999, 150_000),
            ];
            for (revenue, expected) in cases {
                assert_eq!(
                    rules.income_adjustment(Yen::new(revenue)).unwrap(),
                    Yen::new(expected),
                    "year {year} revenue {revenue}"
                );
            }
        }
    }

    #[test]
    fn income_adjustment_rounds_up_one_yen() {
        let rules = rules(2025);
        // 8,500,001 の 10% は 0.1 円 -> 1 円に切上げ。
        assert_eq!(
            rules.income_adjustment(Yen::new(8_500_001)).unwrap(),
            Yen::new(1)
        );
        // 8,500,010 の 10% は 1 円。
        assert_eq!(
            rules.income_adjustment(Yen::new(8_500_010)).unwrap(),
            Yen::new(1)
        );
        // 8,500,011 の 10% は 1.1 円 -> 2 円に切上げ。
        assert_eq!(
            rules.income_adjustment(Yen::new(8_500_011)).unwrap(),
            Yen::new(2)
        );
    }

    #[test]
    fn income_adjustment_rejects_negative() {
        let err = rules(2025).income_adjustment(Yen::new(-1)).unwrap_err();
        assert_eq!(
            err,
            TaxError::NegativeAmount {
                field: "salary_revenue",
                value: Yen::new(-1)
            }
        );
    }
}
