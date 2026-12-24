use crate::ledger::LedgerError;

/// 償却率。千分率（0.200 = 200）。保証率は 10 万分率（0.06552 = 6552）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepreciationRate {
    /// 償却率（千分率）。
    pub rate_thousandths: u16,
    /// 改定償却率（千分率）。2 年は `None`。
    pub revised_rate_thousandths: Option<u16>,
    /// 保証率（10 万分率）。2 年は `None`。
    pub guarantee_per_100_000: Option<u32>,
}

/// 耐用年数の範囲（2..=50）。
pub const MIN_USEFUL_LIFE: u16 = 2;
/// 耐用年数の範囲（2..=50）。
pub const MAX_USEFUL_LIFE: u16 = 50;

/// 定額法の償却率（千分率）。1/耐用年数を小数点以下3位未満切り上げ。
///
/// 例: 3年 → 334、10年 → 100、50年 → 20。
///
/// # Errors
///
/// 耐用年数が 2..=50 の範囲外のとき [`LedgerError::InvalidUsefulLife`]。
pub fn straight_line_rate(useful_life: u16) -> Result<u16, LedgerError> {
    if !(MIN_USEFUL_LIFE..=MAX_USEFUL_LIFE).contains(&useful_life) {
        return Err(LedgerError::InvalidUsefulLife(useful_life));
    }
    let n = i32::from(useful_life);
    let rate = (1000 + n - 1) / n;
    u16::try_from(rate).map_err(|_| LedgerError::InvalidUsefulLife(useful_life))
}

/// 平成24年4月1日以後取得資産の 200% 定率法の率（耐用年数省令 別表第十）。
///
/// 2 年は改定償却率・保証率なし。3〜50 年は表の値。
///
/// # Errors
///
/// 耐用年数が 2..=50 の範囲外のとき [`LedgerError::InvalidUsefulLife`]。
pub fn declining_balance_rate(useful_life: u16) -> Result<DepreciationRate, LedgerError> {
    if !(MIN_USEFUL_LIFE..=MAX_USEFUL_LIFE).contains(&useful_life) {
        return Err(LedgerError::InvalidUsefulLife(useful_life));
    }
    let index = usize::from(useful_life - MIN_USEFUL_LIFE);
    let (_, rate, revised, guarantee) = DECLINING_RATES[index];
    Ok(DepreciationRate {
        rate_thousandths: rate,
        revised_rate_thousandths: revised,
        guarantee_per_100_000: guarantee,
    })
}

/// 耐用年数省令 別表第十（令和8年5月22日施行版）の 2〜50 年。
///
/// 各行は `(耐用年数, 償却率 千分率, 改定償却率 千分率, 保証率 10万分率)`。
const DECLINING_RATES: [(u16, u16, Option<u16>, Option<u32>); 49] = [
    (2, 1000, None, None),
    (3, 667, Some(1000), Some(11089)),
    (4, 500, Some(1000), Some(12499)),
    (5, 400, Some(500), Some(10800)),
    (6, 333, Some(334), Some(9911)),
    (7, 286, Some(334), Some(8680)),
    (8, 250, Some(334), Some(7909)),
    (9, 222, Some(250), Some(7126)),
    (10, 200, Some(250), Some(6552)),
    (11, 182, Some(200), Some(5992)),
    (12, 167, Some(200), Some(5566)),
    (13, 154, Some(167), Some(5180)),
    (14, 143, Some(167), Some(4854)),
    (15, 133, Some(143), Some(4565)),
    (16, 125, Some(143), Some(4294)),
    (17, 118, Some(125), Some(4038)),
    (18, 111, Some(112), Some(3884)),
    (19, 105, Some(112), Some(3693)),
    (20, 100, Some(112), Some(3486)),
    (21, 95, Some(100), Some(3335)),
    (22, 91, Some(100), Some(3182)),
    (23, 87, Some(91), Some(3052)),
    (24, 83, Some(84), Some(2969)),
    (25, 80, Some(84), Some(2841)),
    (26, 77, Some(84), Some(2716)),
    (27, 74, Some(77), Some(2624)),
    (28, 71, Some(72), Some(2568)),
    (29, 69, Some(72), Some(2463)),
    (30, 67, Some(72), Some(2366)),
    (31, 65, Some(67), Some(2286)),
    (32, 63, Some(67), Some(2216)),
    (33, 61, Some(63), Some(2161)),
    (34, 59, Some(63), Some(2097)),
    (35, 57, Some(59), Some(2051)),
    (36, 56, Some(59), Some(1974)),
    (37, 54, Some(56), Some(1950)),
    (38, 53, Some(56), Some(1882)),
    (39, 51, Some(53), Some(1860)),
    (40, 50, Some(53), Some(1791)),
    (41, 49, Some(50), Some(1741)),
    (42, 48, Some(50), Some(1694)),
    (43, 47, Some(48), Some(1664)),
    (44, 45, Some(46), Some(1664)),
    (45, 44, Some(46), Some(1634)),
    (46, 43, Some(44), Some(1601)),
    (47, 43, Some(44), Some(1532)),
    (48, 42, Some(44), Some(1499)),
    (49, 41, Some(42), Some(1475)),
    (50, 40, Some(42), Some(1440)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_line_rates_match_nta_table() {
        assert_eq!(straight_line_rate(2).unwrap(), 500);
        assert_eq!(straight_line_rate(3).unwrap(), 334);
        assert_eq!(straight_line_rate(5).unwrap(), 200);
        assert_eq!(straight_line_rate(6).unwrap(), 167);
        assert_eq!(straight_line_rate(7).unwrap(), 143);
        assert_eq!(straight_line_rate(9).unwrap(), 112);
        assert_eq!(straight_line_rate(10).unwrap(), 100);
        assert_eq!(straight_line_rate(18).unwrap(), 56);
        assert_eq!(straight_line_rate(50).unwrap(), 20);
    }

    #[test]
    fn declining_balance_rates_match_nta_table() {
        assert_eq!(
            declining_balance_rate(2).unwrap(),
            DepreciationRate {
                rate_thousandths: 1000,
                revised_rate_thousandths: None,
                guarantee_per_100_000: None,
            }
        );
        assert_eq!(
            declining_balance_rate(3).unwrap(),
            DepreciationRate {
                rate_thousandths: 667,
                revised_rate_thousandths: Some(1000),
                guarantee_per_100_000: Some(11089),
            }
        );
        assert_eq!(
            declining_balance_rate(5).unwrap(),
            DepreciationRate {
                rate_thousandths: 400,
                revised_rate_thousandths: Some(500),
                guarantee_per_100_000: Some(10800),
            }
        );
        assert_eq!(
            declining_balance_rate(10).unwrap(),
            DepreciationRate {
                rate_thousandths: 200,
                revised_rate_thousandths: Some(250),
                guarantee_per_100_000: Some(6552),
            }
        );
        assert_eq!(
            declining_balance_rate(18).unwrap(),
            DepreciationRate {
                rate_thousandths: 111,
                revised_rate_thousandths: Some(112),
                guarantee_per_100_000: Some(3884),
            }
        );
        assert_eq!(
            declining_balance_rate(50).unwrap(),
            DepreciationRate {
                rate_thousandths: 40,
                revised_rate_thousandths: Some(42),
                guarantee_per_100_000: Some(1440),
            }
        );
    }

    #[test]
    fn all_rates_are_defined_in_range() {
        for useful_life in MIN_USEFUL_LIFE..=MAX_USEFUL_LIFE {
            let straight = straight_line_rate(useful_life).unwrap();
            assert!(straight > 0);
            let declining = declining_balance_rate(useful_life).unwrap();
            assert!(declining.rate_thousandths > 0);
            if useful_life == 2 {
                assert!(declining.revised_rate_thousandths.is_none());
                assert!(declining.guarantee_per_100_000.is_none());
            } else {
                assert!(declining.revised_rate_thousandths.is_some());
                assert!(declining.guarantee_per_100_000.is_some());
            }
        }
    }

    #[test]
    fn rejects_out_of_range_useful_life() {
        for useful_life in [0, 1, 51, u16::MAX] {
            assert!(matches!(
                straight_line_rate(useful_life),
                Err(LedgerError::InvalidUsefulLife(value)) if value == useful_life
            ));
            assert!(matches!(
                declining_balance_rate(useful_life),
                Err(LedgerError::InvalidUsefulLife(value)) if value == useful_life
            ));
        }
    }
}
