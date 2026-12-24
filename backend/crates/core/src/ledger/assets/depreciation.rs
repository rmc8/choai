use crate::ledger::LedgerError;
use crate::{IsoDate, TaxYear, Yen, mul_div_ceil};

use super::rates::{DepreciationRate, declining_balance_rate, straight_line_rate};
use super::types::{DepreciationMethod, ExpensePolicy, FixedAsset};

/// 1 年分の償却計算結果。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DepreciationEntry {
    /// 資産 ID。
    pub asset_id: i64,
    /// 対象年度。
    pub fiscal_year: TaxYear,
    /// 期首帳簿価額。
    pub opening_book_value: Yen,
    /// その年の償却費。
    pub depreciation: Yen,
    /// 期末帳簿価額。
    pub closing_book_value: Yen,
    /// その年の業務供用月数（1..=12）。
    pub months_used: u8,
    /// 適用した償却方法（少額資産は `None`）。
    pub method_applied: Option<DepreciationMethod>,
    /// 定率法で改定償却率に切り替わったか。
    pub switched_to_revised: bool,
    /// 取得価額の扱い。
    pub policy: ExpensePolicy,
}

/// 記帳済みの償却費。`journal_id` は仕訳削除時に `NULL` になり得る。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DepreciationPost {
    /// 償却計算結果。
    pub entry: DepreciationEntry,
    /// 紐づく仕訳 ID。
    pub journal_id: Option<i64>,
}

/// 帳簿への記帳結果 1 件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostedDepreciation {
    /// 資産 ID。
    pub asset_id: i64,
    /// 対象年度。
    pub fiscal_year: TaxYear,
    /// 作成した仕訳 ID。
    pub journal_id: i64,
    /// 記帳した償却費。
    pub depreciation: Yen,
}

/// 帳簿への記帳結果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DepreciationPostSummary {
    /// 新規に記帳した明細。
    pub posted: Vec<PostedDepreciation>,
    /// 既に記帳済みでスキップした件数。
    pub skipped: usize,
    /// 新規に記帳した償却費の合計。
    pub total_depreciation: Yen,
}

/// その年に業務へ供した月数（1..=12）。供用月を含む。
///
/// 年より後に供用開始なら 0。例: 7月供用 → 6か月、12月供用 → 1か月。
#[must_use]
pub fn months_used_in_year(service_start_date: &IsoDate, year: TaxYear) -> u8 {
    let start_year = service_start_date.year();
    if year.year() < start_year {
        return 0;
    }
    if year.year() > start_year {
        return 12;
    }
    13 - service_start_date.month()
}

/// 業務供用年から `through_year` までの償却スケジュール（償却費 > 0 の年のみ）。
///
/// 少額資産（`ImmediateExpense` / `SmallBusinessSpecial`）は業務供用年の 1 件だけを返す。
///
/// # Errors
///
/// 耐用年数・償却方法・率が不正な場合、または金額計算が `i64` の範囲を超えた場合。
pub fn depreciation_schedule(
    asset: &FixedAsset,
    through_year: TaxYear,
) -> Result<Vec<DepreciationEntry>, LedgerError> {
    let service_year = tax_year_of(&asset.service_start_date)?;
    if through_year < service_year {
        return Ok(Vec::new());
    }
    match asset.policy {
        ExpensePolicy::ImmediateExpense | ExpensePolicy::SmallBusinessSpecial => {
            let months = months_used_in_year(&asset.service_start_date, service_year);
            Ok(vec![DepreciationEntry {
                asset_id: asset.id,
                fiscal_year: service_year,
                opening_book_value: asset.acquisition_cost,
                depreciation: asset.acquisition_cost,
                closing_book_value: Yen::ZERO,
                months_used: months,
                method_applied: None,
                switched_to_revised: false,
                policy: asset.policy,
            }])
        }
        ExpensePolicy::Depreciable => depreciable_schedule(asset, service_year, through_year),
    }
}

fn straight_line_for_year(cost: Yen, rate: u16, months: u8) -> Result<Yen, LedgerError> {
    Ok(mul_div_ceil(
        cost,
        i64::from(rate) * i64::from(months),
        12_000,
    )?)
}

fn declining_for_year(
    asset: &FixedAsset,
    opening: Yen,
    rate: DepreciationRate,
    months: u8,
    revised_acquisition: &mut Option<Yen>,
) -> Result<(Yen, bool), LedgerError> {
    let use_revised = rate.guarantee_per_100_000.is_some_and(|guarantee| {
        let left = i128::from(opening.as_i64()) * i128::from(rate.rate_thousandths) * 100;
        let right = i128::from(asset.acquisition_cost.as_i64()) * i128::from(guarantee);
        left < right
    });
    if use_revised {
        let revised_acq = *revised_acquisition.get_or_insert(opening);
        let revised_rate = rate
            .revised_rate_thousandths
            .ok_or(LedgerError::PolicyNotAllowed {
                policy: asset.policy,
                reason: "改定償却率がありません",
            })?;
        Ok((
            mul_div_ceil(
                revised_acq,
                i64::from(revised_rate) * i64::from(months),
                12_000,
            )?,
            true,
        ))
    } else {
        Ok((
            mul_div_ceil(
                opening,
                i64::from(rate.rate_thousandths) * i64::from(months),
                12_000,
            )?,
            false,
        ))
    }
}

fn depreciable_schedule(
    asset: &FixedAsset,
    service_year: TaxYear,
    through_year: TaxYear,
) -> Result<Vec<DepreciationEntry>, LedgerError> {
    let useful_life = asset
        .useful_life_years
        .ok_or(LedgerError::InvalidUsefulLife(0))?;
    let method = asset.method.ok_or(LedgerError::PolicyNotAllowed {
        policy: asset.policy,
        reason: "償却方法がありません",
    })?;
    if method == DepreciationMethod::DecliningBalance
        && (asset.acquisition_date.as_str() < "2012-04-01"
            || !asset
                .class
                .allows_declining_balance(&asset.acquisition_date))
    {
        return Err(LedgerError::MethodNotAllowed {
            class: asset.class,
            method,
        });
    }

    let straight_rate = if method == DepreciationMethod::StraightLine {
        Some(straight_line_rate(useful_life)?)
    } else {
        None
    };
    let declining_rate = if method == DepreciationMethod::DecliningBalance {
        Some(declining_balance_rate(useful_life)?)
    } else {
        None
    };

    let start_year = service_year.year();
    let end_year = through_year.year();
    let mut opening = asset.acquisition_cost;
    let mut revised_acquisition: Option<Yen> = None;
    let mut entries = Vec::new();

    for year_value in start_year..=end_year {
        if opening.as_i64() <= 1 {
            break;
        }
        let year = TaxYear::new(year_value).map_err(LedgerError::Kernel)?;
        let months = if year_value == start_year {
            months_used_in_year(&asset.service_start_date, year)
        } else {
            12
        };
        if months == 0 {
            break;
        }

        let (raw_depreciation, switched_to_revised) = match method {
            DepreciationMethod::StraightLine => {
                let rate = straight_rate.ok_or(LedgerError::InvalidUsefulLife(useful_life))?;
                (
                    straight_line_for_year(asset.acquisition_cost, rate, months)?,
                    false,
                )
            }
            DepreciationMethod::DecliningBalance => {
                let rate = declining_rate.ok_or(LedgerError::InvalidUsefulLife(useful_life))?;
                declining_for_year(asset, opening, rate, months, &mut revised_acquisition)?
            }
        };

        let max_depreciation = opening.checked_sub(Yen::new(1))?;
        let depreciation = if raw_depreciation > max_depreciation {
            max_depreciation
        } else {
            raw_depreciation
        };
        if depreciation.as_i64() <= 0 {
            break;
        }
        let closing = opening.checked_sub(depreciation)?;
        entries.push(DepreciationEntry {
            asset_id: asset.id,
            fiscal_year: year,
            opening_book_value: opening,
            depreciation,
            closing_book_value: closing,
            months_used: months,
            method_applied: Some(method),
            switched_to_revised,
            policy: asset.policy,
        });
        opening = closing;
        if closing.as_i64() <= 1 {
            break;
        }
    }

    Ok(entries)
}

/// 指定年の 1 件。スケジュールに無い年は `None`。
///
/// # Errors
///
/// 耐用年数・償却方法・率が不正な場合、または金額計算が `i64` の範囲を超えた場合。
pub fn depreciation_for_year(
    asset: &FixedAsset,
    year: TaxYear,
) -> Result<Option<DepreciationEntry>, LedgerError> {
    let schedule = depreciation_schedule(asset, year)?;
    Ok(schedule.into_iter().find(|entry| entry.fiscal_year == year))
}

fn tax_year_of(date: &IsoDate) -> Result<TaxYear, LedgerError> {
    TaxYear::new(date.year()).map_err(LedgerError::Kernel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::assets::types::AssetClass;
    fn date(value: &str) -> IsoDate {
        IsoDate::new(value).unwrap()
    }

    fn year(value: i32) -> TaxYear {
        TaxYear::new(value).unwrap()
    }

    fn asset(
        class: AssetClass,
        acquired: &str,
        service: &str,
        cost: i64,
        useful_life: Option<u16>,
        method: Option<DepreciationMethod>,
        policy: ExpensePolicy,
    ) -> FixedAsset {
        FixedAsset {
            id: 1,
            name: "テスト資産".to_owned(),
            class,
            acquisition_date: date(acquired),
            service_start_date: date(service),
            acquisition_cost: Yen::new(cost),
            useful_life_years: useful_life,
            method,
            policy,
            is_short_life: false,
            is_for_leasing: false,
            asset_account_code: "1001".to_owned(),
            accumulated_depreciation_account_code: Some("1002".to_owned()),
            depreciation_expense_account_code: "5001".to_owned(),
        }
    }

    fn depreciable(
        acquired: &str,
        service: &str,
        cost: i64,
        useful_life: u16,
        method: DepreciationMethod,
    ) -> FixedAsset {
        asset(
            AssetClass::ToolsFixtures,
            acquired,
            service,
            cost,
            Some(useful_life),
            Some(method),
            ExpensePolicy::Depreciable,
        )
    }

    fn amounts(entries: &[DepreciationEntry]) -> Vec<i64> {
        entries
            .iter()
            .map(|entry| entry.depreciation.as_i64())
            .collect()
    }

    #[test]
    fn months_used_counts_service_month() {
        let start = date("2025-07-15");
        assert_eq!(months_used_in_year(&start, year(2024)), 0);
        assert_eq!(months_used_in_year(&start, year(2025)), 6);
        assert_eq!(months_used_in_year(&start, year(2026)), 12);
        assert_eq!(months_used_in_year(&date("2025-12-31"), year(2025)), 1);
        assert_eq!(months_used_in_year(&date("2025-01-01"), year(2025)), 12);
    }

    #[test]
    fn straight_line_ten_years_matches_nta_example() {
        let asset = depreciable(
            "2025-01-01",
            "2025-01-01",
            1_000_000,
            10,
            DepreciationMethod::StraightLine,
        );
        let schedule = depreciation_schedule(&asset, year(2034)).unwrap();
        assert_eq!(schedule.len(), 10);
        assert_eq!(
            amounts(&schedule),
            vec![
                100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000, 100_000,
                99_999
            ]
        );
        assert_eq!(schedule[9].closing_book_value, Yen::new(1));
    }

    #[test]
    fn straight_line_mid_year_and_ceil() {
        let mid = depreciable(
            "2025-07-01",
            "2025-07-15",
            1_000_000,
            10,
            DepreciationMethod::StraightLine,
        );
        let schedule = depreciation_schedule(&mid, year(2025)).unwrap();
        assert_eq!(schedule[0].depreciation, Yen::new(50_000));
        assert_eq!(schedule[0].months_used, 6);

        let ceil_asset = depreciable(
            "2025-01-01",
            "2025-01-01",
            100_001,
            3,
            DepreciationMethod::StraightLine,
        );
        let schedule = depreciation_schedule(&ceil_asset, year(2025)).unwrap();
        assert_eq!(schedule[0].depreciation, Yen::new(33_401));
    }

    #[test]
    fn declining_balance_ten_years_matches_nta_example() {
        let asset = depreciable(
            "2025-01-01",
            "2025-01-01",
            1_000_000,
            10,
            DepreciationMethod::DecliningBalance,
        );
        let schedule = depreciation_schedule(&asset, year(2034)).unwrap();
        assert_eq!(schedule.len(), 10);
        assert_eq!(
            amounts(&schedule),
            vec![
                200_000, 160_000, 128_000, 102_400, 81_920, 65_536, 65_536, 65_536, 65_536, 65_535
            ]
        );
        assert!(schedule[6].switched_to_revised);
        assert_eq!(schedule[9].closing_book_value, Yen::new(1));
    }

    #[test]
    fn declining_balance_three_years_and_two_years() {
        let three = depreciable(
            "2025-01-01",
            "2025-01-01",
            100_000,
            3,
            DepreciationMethod::DecliningBalance,
        );
        let schedule = depreciation_schedule(&three, year(2027)).unwrap();
        assert_eq!(amounts(&schedule), vec![66_700, 22_212, 11_087]);
        assert!(schedule[2].switched_to_revised);
        assert_eq!(schedule[2].closing_book_value, Yen::new(1));

        let two = depreciable(
            "2025-01-01",
            "2025-01-01",
            100_000,
            2,
            DepreciationMethod::DecliningBalance,
        );
        let schedule = depreciation_schedule(&two, year(2030)).unwrap();
        assert_eq!(amounts(&schedule), vec![99_999]);
        assert_eq!(schedule[0].closing_book_value, Yen::new(1));
    }

    #[test]
    fn declining_balance_mid_year() {
        let asset = depreciable(
            "2025-07-01",
            "2025-07-01",
            1_000_000,
            10,
            DepreciationMethod::DecliningBalance,
        );
        let schedule = depreciation_schedule(&asset, year(2025)).unwrap();
        assert_eq!(schedule[0].depreciation, Yen::new(100_000));
        assert_eq!(schedule[0].months_used, 6);
        assert_eq!(schedule[0].closing_book_value, Yen::new(900_000));
    }

    #[test]
    fn small_assets_expense_in_service_year() {
        let immediate = asset(
            AssetClass::ToolsFixtures,
            "2025-01-01",
            "2025-07-15",
            99_999,
            None,
            None,
            ExpensePolicy::ImmediateExpense,
        );
        let schedule = depreciation_schedule(&immediate, year(2026)).unwrap();
        assert_eq!(schedule.len(), 1);
        assert_eq!(schedule[0].fiscal_year, year(2025));
        assert_eq!(schedule[0].depreciation, Yen::new(99_999));
        assert_eq!(schedule[0].closing_book_value, Yen::ZERO);
        assert_eq!(schedule[0].months_used, 6);
        assert!(schedule[0].method_applied.is_none());

        let special = asset(
            AssetClass::ToolsFixtures,
            "2026-04-01",
            "2026-04-01",
            399_999,
            None,
            None,
            ExpensePolicy::SmallBusinessSpecial,
        );
        let schedule = depreciation_schedule(&special, year(2026)).unwrap();
        assert_eq!(schedule[0].depreciation, Yen::new(399_999));
        assert_eq!(depreciation_for_year(&special, year(2027)).unwrap(), None);
    }

    #[test]
    fn schedule_is_empty_before_service_and_after_fully_depreciated() {
        let asset = depreciable(
            "2025-01-01",
            "2025-01-01",
            100_000,
            2,
            DepreciationMethod::StraightLine,
        );
        assert_eq!(
            depreciation_schedule(&asset, year(2024)).unwrap(),
            Vec::<DepreciationEntry>::new()
        );
        assert_eq!(depreciation_for_year(&asset, year(2027)).unwrap(), None);
        let schedule = depreciation_schedule(&asset, year(2030)).unwrap();
        assert_eq!(amounts(&schedule), vec![50_000, 49_999]);
    }

    #[test]
    fn invalid_declining_asset_errors() {
        let building = asset(
            AssetClass::Building,
            "2025-01-01",
            "2025-01-01",
            1_000_000,
            Some(10),
            Some(DepreciationMethod::DecliningBalance),
            ExpensePolicy::Depreciable,
        );
        assert!(matches!(
            depreciation_schedule(&building, year(2025)),
            Err(LedgerError::MethodNotAllowed { .. })
        ));

        let mut missing = asset(
            AssetClass::ToolsFixtures,
            "2025-01-01",
            "2025-01-01",
            1_000_000,
            None,
            Some(DepreciationMethod::StraightLine),
            ExpensePolicy::Depreciable,
        );
        assert!(matches!(
            depreciation_schedule(&missing, year(2025)),
            Err(LedgerError::InvalidUsefulLife(0))
        ));
        missing.useful_life_years = Some(4);
        missing.method = None;
        assert!(matches!(
            depreciation_schedule(&missing, year(2025)),
            Err(LedgerError::PolicyNotAllowed { .. })
        ));
    }
}
