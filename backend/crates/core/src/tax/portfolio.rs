//! 配当控除（国税庁 No.1250 の 4 パターン）。
//!
//! 対象は総合課税を選択した配当所得のうち国内株式の剰余金配当等と
//! 証券投資信託の収益の分配。外国法人の配当等は対象外。
//! 各乗算は 1 円未満切捨て。控除額は算出所得税額を限度とする（上限は呼び出し側で適用）。

use crate::{Yen, mul_div_floor};

use crate::tax::TaxError;
use crate::tax::types::GeneralDividendIncome;

/// 配当控除の境界となる課税総所得金額等（円）。
const TEN_MILLION: i64 = 10_000_000;

/// 配当控除額（算出所得税額による上限適用前）を計算する。
///
/// `comprehensive_taxable_income` は課税総所得金額、`separate_taxable_base` は
/// 分離課税の課税標準（いずれも 1,000 円未満切捨て後）。課税総所得金額等
/// `T = comprehensive + separate` に対し No.1250 の 4 パターンを適用する。
///
/// # Errors
///
/// 金額の加減算が `i64` の範囲を超えたとき。
pub fn dividend_credit(
    comprehensive_taxable_income: Yen,
    separate_taxable_base: Yen,
    general: GeneralDividendIncome,
) -> Result<Yen, TaxError> {
    let t = comprehensive_taxable_income.checked_add(separate_taxable_base)?;
    let s = general.domestic_stock;
    let f = general.fund_distribution;
    if t <= Yen::new(TEN_MILLION) {
        // パターン1: S×10% + F×5%。
        let stock = mul_div_floor(s, 10, 100)?;
        let fund = mul_div_floor(f, 5, 100)?;
        return Ok(stock.checked_add(fund)?);
    }
    let t_minus_f = t.checked_sub(f)?;
    if t_minus_f <= Yen::new(TEN_MILLION) {
        // パターン2: A = T − 1,000万。F のうち A まで 2.5%、残り 5%、S は 10%。
        let a = t.checked_sub(Yen::new(TEN_MILLION))?;
        let f_low = f.min(a);
        let f_high = f.checked_sub(f_low)?;
        let stock = mul_div_floor(s, 10, 100)?;
        let fund_low = mul_div_floor(f_low, 25, 1_000)?;
        let fund_high = mul_div_floor(f_high, 5, 100)?;
        return Yen::checked_sum([stock, fund_low, fund_high]).map_err(TaxError::from);
    }
    let t_minus_s_f = t_minus_f.checked_sub(s)?;
    if t_minus_s_f > Yen::new(TEN_MILLION) {
        // パターン4: S×5% + F×2.5%。
        let stock = mul_div_floor(s, 5, 100)?;
        let fund = mul_div_floor(f, 25, 1_000)?;
        return Ok(stock.checked_add(fund)?);
    }
    // パターン3: B = T − 1,000万 − F（0 < B <= S）。S のうち B まで 5%、残り 10%、F は 2.5%。
    let b = t_minus_f.checked_sub(Yen::new(TEN_MILLION))?;
    let stock_low = s.min(b);
    let stock_high = s.checked_sub(stock_low)?;
    let low = mul_div_floor(stock_low, 5, 100)?;
    let high = mul_div_floor(stock_high, 10, 100)?;
    let fund = mul_div_floor(f, 25, 1_000)?;
    Yen::checked_sum([low, high, fund]).map_err(TaxError::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn general(stock: i64, fund: i64) -> GeneralDividendIncome {
        GeneralDividendIncome {
            domestic_stock: Yen::new(stock),
            fund_distribution: Yen::new(fund),
            foreign: Yen::ZERO,
        }
    }

    #[test]
    fn pattern1_ten_million_or_less() {
        // T = 10,000,000 ちょうど。S 6,000,000×10% = 600,000、F 4,000,000×5% = 200,000。
        let credit = dividend_credit(
            Yen::new(10_000_000),
            Yen::ZERO,
            general(6_000_000, 4_000_000),
        )
        .unwrap();
        assert_eq!(credit, Yen::new(800_000));
        // 外国配当は対象外。
        let with_foreign = GeneralDividendIncome {
            foreign: Yen::new(3_000_000),
            ..general(6_000_000, 4_000_000)
        };
        assert_eq!(
            dividend_credit(Yen::new(10_000_000), Yen::ZERO, with_foreign).unwrap(),
            Yen::new(800_000)
        );
    }

    #[test]
    fn pattern2_fund_straddles_threshold() {
        // T = 12,000,000、F = 4,000,000（T − F = 8,000,000 <= 10,000,000）、S = 8,000,000。
        // A = 2,000,000。S 10% = 800,000、F のうち 2,000,000×2.5% = 50,000、
        // 残り 2,000,000×5% = 100,000。合計 950,000。
        let credit = dividend_credit(
            Yen::new(12_000_000),
            Yen::ZERO,
            general(8_000_000, 4_000_000),
        )
        .unwrap();
        assert_eq!(credit, Yen::new(950_000));
    }

    #[test]
    fn pattern2_boundary_t_minus_f_exact_ten_million() {
        // T = 12,000,000、F = 2,000,000（T − F = 10,000,000）、S = 10,000,000。
        // A = 2,000,000、F 全額が 2.5%。S 10% = 1,000,000、F 50,000。合計 1,050,000。
        let credit = dividend_credit(
            Yen::new(12_000_000),
            Yen::ZERO,
            general(10_000_000, 2_000_000),
        )
        .unwrap();
        assert_eq!(credit, Yen::new(1_050_000));
    }

    #[test]
    fn pattern3_stock_straddles_threshold() {
        // T = 13,000,000、F = 1,000,000（T − F = 12,000,000 > 10,000,000）、
        // S = 4,000,000（T − S − F = 8,000,000 <= 10,000,000）。B = 2,000,000。
        // S のうち 2,000,000×5% = 100,000、残り 2,000,000×10% = 200,000、F 2.5% = 25,000。
        let credit = dividend_credit(
            Yen::new(13_000_000),
            Yen::ZERO,
            general(4_000_000, 1_000_000),
        )
        .unwrap();
        assert_eq!(credit, Yen::new(325_000));
    }

    #[test]
    fn pattern4_all_above_threshold() {
        // T = 40,000,000、S = 20,000,000、F = 4,000,000（T − S − F = 16,000,000 > 10,000,000）。
        // S 5% = 1,000,000、F 2.5% = 100,000。
        let credit = dividend_credit(
            Yen::new(40_000_000),
            Yen::ZERO,
            general(20_000_000, 4_000_000),
        )
        .unwrap();
        assert_eq!(credit, Yen::new(1_100_000));
    }

    #[test]
    fn separate_taxable_base_counts_in_total() {
        // 総合 8,000,000 + 分離 4,000,000 = T 12,000,000（パターン2）。
        // F 2,000,000 全額 2.5%、S 4,000,000×10%。
        let credit = dividend_credit(
            Yen::new(8_000_000),
            Yen::new(4_000_000),
            general(4_000_000, 2_000_000),
        )
        .unwrap();
        assert_eq!(credit, Yen::new(450_000));
    }

    #[test]
    fn each_multiplication_floors_to_yen() {
        // パターン1: S 1×10% = 0.1 → 0、F 1×5% = 0.05 → 0。
        assert_eq!(
            dividend_credit(Yen::new(1_000_000), Yen::ZERO, general(1, 1)).unwrap(),
            Yen::ZERO
        );
        // S 15 × 10% = 1.5 → 1、F 15 × 5% = 0.75 → 0。
        assert_eq!(
            dividend_credit(Yen::new(1_000_000), Yen::ZERO, general(15, 15)).unwrap(),
            Yen::new(1)
        );
        // パターン4: S 15×5% = 0.75、F 15×2.5% = 0.375 → 0。
        assert_eq!(
            dividend_credit(Yen::new(40_000_000), Yen::ZERO, general(15, 15)).unwrap(),
            Yen::ZERO
        );
    }

    #[test]
    fn no_domestic_dividends_gives_zero() {
        let foreign_only = GeneralDividendIncome {
            foreign: Yen::new(5_000_000),
            ..general(0, 0)
        };
        assert_eq!(
            dividend_credit(Yen::new(8_000_000), Yen::ZERO, foreign_only).unwrap(),
            Yen::ZERO
        );
    }
}
