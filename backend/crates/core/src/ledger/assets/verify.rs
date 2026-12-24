use std::collections::{BTreeMap, BTreeSet};

use crate::ledger::verify::{VerifyCode, VerifyIssue};
use crate::ledger::{Account, FiscalYear, LedgerError};
use crate::{TaxYear, Yen};

use super::depreciation::{DepreciationPost, depreciation_schedule};
use super::types::ExpensePolicy;
use super::validate::{validate_asset, validate_small_special_limit};

/// DB に依存しない検査。資産の検証、少額特例上限、記帳済み償却費の再計算一致を検査する。
#[must_use]
pub fn verify_asset_records(
    accounts: &[Account],
    fiscal_years: &[FiscalYear],
    assets: &[super::types::FixedAsset],
    posts: &[DepreciationPost],
) -> Vec<VerifyIssue> {
    let mut issues = Vec::new();
    verify_asset_fields(accounts, assets, &mut issues);
    verify_small_special_limits(assets, &mut issues);
    verify_posts(assets, fiscal_years, posts, &mut issues);
    issues
}

fn verify_asset_fields(
    accounts: &[Account],
    assets: &[super::types::FixedAsset],
    issues: &mut Vec<VerifyIssue>,
) {
    for asset in assets {
        if let Err(error) = validate_asset(&asset.to_new(), accounts) {
            issues.push(VerifyIssue {
                code: map_asset_error(&error),
                subject: format!("asset:{}", asset.id),
                message: error.to_string(),
            });
        }
    }
}

fn verify_small_special_limits(assets: &[super::types::FixedAsset], issues: &mut Vec<VerifyIssue>) {
    let mut service_years = BTreeSet::new();
    for asset in assets {
        if asset.policy == ExpensePolicy::SmallBusinessSpecial {
            service_years.insert(asset.service_start_date.year());
        }
    }
    for year_value in service_years {
        if let Ok(year) = TaxYear::new(year_value)
            && let Err(error) = validate_small_special_limit(assets, year)
        {
            issues.push(VerifyIssue {
                code: VerifyCode::AssetSmallSpecialLimitExceeded,
                subject: format!("asset_service_year:{year_value}"),
                message: error.to_string(),
            });
        }
    }
}

fn verify_posts(
    assets: &[super::types::FixedAsset],
    fiscal_years: &[FiscalYear],
    posts: &[DepreciationPost],
    issues: &mut Vec<VerifyIssue>,
) {
    let fiscal_year_set: BTreeSet<i32> = fiscal_years
        .iter()
        .map(|fiscal_year| fiscal_year.year.year())
        .collect();
    let mut accumulated: BTreeMap<i64, Yen> = BTreeMap::new();

    for post in posts {
        let entry = &post.entry;
        let subject = format!("asset:{}:{}", entry.asset_id, entry.fiscal_year.year());
        if !fiscal_year_set.contains(&entry.fiscal_year.year()) {
            issues.push(VerifyIssue {
                code: VerifyCode::DepreciationUnknownFiscalYear,
                subject: subject.clone(),
                message: format!(
                    "償却エントリの会計年度が存在しません: {}",
                    entry.fiscal_year.year()
                ),
            });
        }
        let Some(asset) = assets.iter().find(|asset| asset.id == entry.asset_id) else {
            issues.push(VerifyIssue {
                code: VerifyCode::DepreciationOrphan,
                subject,
                message: format!("資産が存在しません: asset_id={}", entry.asset_id),
            });
            continue;
        };
        if post.journal_id.is_none() {
            issues.push(VerifyIssue {
                code: VerifyCode::DepreciationJournalMissing,
                subject: subject.clone(),
                message: "記帳済み償却費に仕訳が紐づいていません".to_owned(),
            });
        }

        let expected_closing = entry.opening_book_value.checked_sub(entry.depreciation);
        let closing_ok = matches!(
            expected_closing,
            Ok(value) if value == entry.closing_book_value
        );
        let amount_ok = entry.depreciation.as_i64() > 0;
        let months_ok = (1..=12).contains(&entry.months_used);
        if !closing_ok || !amount_ok || !months_ok {
            issues.push(VerifyIssue {
                code: VerifyCode::DepreciationMismatch,
                subject: subject.clone(),
                message: "償却エントリの金額・月数が整合しません".to_owned(),
            });
        }

        match depreciation_schedule(asset, entry.fiscal_year) {
            Ok(schedule) => {
                let expected = schedule
                    .into_iter()
                    .find(|candidate| candidate.fiscal_year == entry.fiscal_year);
                if expected.as_ref() != Some(entry) {
                    issues.push(VerifyIssue {
                        code: VerifyCode::DepreciationMismatch,
                        subject,
                        message: "記帳済み償却費が再計算と一致しません".to_owned(),
                    });
                }
            }
            Err(error) => {
                issues.push(VerifyIssue {
                    code: VerifyCode::DepreciationMismatch,
                    subject,
                    message: format!("償却費を再計算できません: {error}"),
                });
            }
        }

        match accumulated
            .get(&entry.asset_id)
            .copied()
            .unwrap_or(Yen::ZERO)
            .checked_add(entry.depreciation)
        {
            Ok(total) => {
                accumulated.insert(entry.asset_id, total);
            }
            Err(error) => {
                issues.push(VerifyIssue {
                    code: VerifyCode::DepreciationOverDepreciated,
                    subject: format!("asset:{}", entry.asset_id),
                    message: format!("累計償却費の計算がオーバーフローしました: {error}"),
                });
            }
        }
    }

    verify_accumulated(assets, &accumulated, issues);
}

fn verify_accumulated(
    assets: &[super::types::FixedAsset],
    accumulated: &BTreeMap<i64, Yen>,
    issues: &mut Vec<VerifyIssue>,
) {
    for (asset_id, total) in accumulated {
        let Some(asset) = assets.iter().find(|asset| asset.id == *asset_id) else {
            continue;
        };
        let max = match asset.policy {
            ExpensePolicy::Depreciable => asset.acquisition_cost.checked_sub(Yen::new(1)),
            ExpensePolicy::ImmediateExpense | ExpensePolicy::SmallBusinessSpecial => {
                Ok(asset.acquisition_cost)
            }
        };
        if let Ok(max) = max
            && *total > max
        {
            issues.push(VerifyIssue {
                code: VerifyCode::DepreciationOverDepreciated,
                subject: format!("asset:{asset_id}"),
                message: format!(
                    "累計償却費が上限を超えています: 累計 {} 円 > 上限 {} 円",
                    total.as_i64(),
                    max.as_i64()
                ),
            });
        }
    }
}

fn map_asset_error(error: &LedgerError) -> VerifyCode {
    match error {
        LedgerError::AccountNotFound(_) => VerifyCode::AssetUnknownAccount,
        LedgerError::AccountCategoryMismatch { .. } => VerifyCode::AssetAccountCategory,
        LedgerError::MethodNotAllowed { .. } => VerifyCode::AssetMethodNotAllowed,
        LedgerError::PolicyNotAllowed { .. }
        | LedgerError::SmallSpecialThresholdExceeded { .. } => VerifyCode::AssetPolicyNotAllowed,
        LedgerError::SmallSpecialLimitExceeded { .. } => VerifyCode::AssetSmallSpecialLimitExceeded,
        _ => VerifyCode::AssetInvalidField,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IsoDate;
    use crate::ledger::AccountCategory;
    use crate::ledger::assets::types::{AssetClass, DepreciationMethod, FixedAsset};
    use crate::ledger::{FiscalYearStatus, VerifyCode};

    fn date(value: &str) -> IsoDate {
        IsoDate::new(value).unwrap()
    }

    fn year(value: i32) -> TaxYear {
        TaxYear::new(value).unwrap()
    }

    fn accounts() -> Vec<Account> {
        vec![
            Account::new("1001", "工具器具備品", AccountCategory::Asset).unwrap(),
            Account::new("1002", "減価償却累計額", AccountCategory::Asset).unwrap(),
            Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
            Account::new("5001", "減価償却費", AccountCategory::Expense).unwrap(),
        ]
    }

    fn fiscal_years() -> Vec<FiscalYear> {
        vec![
            FiscalYear {
                year: year(2025),
                status: FiscalYearStatus::Open,
            },
            FiscalYear {
                year: year(2026),
                status: FiscalYearStatus::Open,
            },
        ]
    }

    fn asset(id: i64, cost: i64) -> FixedAsset {
        FixedAsset {
            id,
            name: "パソコン".to_owned(),
            class: AssetClass::ToolsFixtures,
            acquisition_date: date("2025-01-01"),
            service_start_date: date("2025-01-01"),
            acquisition_cost: Yen::new(cost),
            useful_life_years: Some(4),
            method: Some(DepreciationMethod::StraightLine),
            policy: ExpensePolicy::Depreciable,
            is_short_life: false,
            is_for_leasing: false,
            asset_account_code: "1001".to_owned(),
            accumulated_depreciation_account_code: Some("1002".to_owned()),
            depreciation_expense_account_code: "5001".to_owned(),
        }
    }

    fn posts_for(asset: &FixedAsset, years: &[i32]) -> Vec<DepreciationPost> {
        years
            .iter()
            .enumerate()
            .filter_map(|(index, year_value)| {
                depreciation_schedule(asset, year(*year_value))
                    .unwrap()
                    .into_iter()
                    .find(|entry| entry.fiscal_year == year(*year_value))
                    .map(|entry| DepreciationPost {
                        entry,
                        journal_id: Some(i64::try_from(index + 1).unwrap()),
                    })
            })
            .collect()
    }

    fn codes(issues: &[VerifyIssue]) -> Vec<VerifyCode> {
        issues.iter().map(|issue| issue.code).collect()
    }

    #[test]
    fn valid_asset_and_posts_are_clean() {
        let asset = asset(1, 400_000);
        let posts = posts_for(&asset, &[2025, 2026]);
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[asset], &posts);
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn reports_invalid_fields_and_accounts() {
        let mut invalid = asset(1, 400_000);
        invalid.name = String::new();
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[invalid], &[]);
        assert_eq!(codes(&issues), vec![VerifyCode::AssetInvalidField]);

        let mut unknown = asset(2, 400_000);
        unknown.asset_account_code = "9999".to_owned();
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[unknown], &[]);
        assert_eq!(codes(&issues), vec![VerifyCode::AssetUnknownAccount]);

        let mut wrong = asset(3, 400_000);
        wrong.asset_account_code = "4001".to_owned();
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[wrong], &[]);
        assert_eq!(codes(&issues), vec![VerifyCode::AssetAccountCategory]);
    }

    #[test]
    fn reports_method_and_policy_errors() {
        let mut building = asset(1, 1_000_000);
        building.class = AssetClass::Building;
        building.method = Some(DepreciationMethod::DecliningBalance);
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[building], &[]);
        assert_eq!(codes(&issues), vec![VerifyCode::AssetMethodNotAllowed]);

        let mut immediate = asset(2, 100_000);
        immediate.policy = ExpensePolicy::ImmediateExpense;
        immediate.useful_life_years = None;
        immediate.method = None;
        immediate.accumulated_depreciation_account_code = None;
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[immediate], &[]);
        assert_eq!(codes(&issues), vec![VerifyCode::AssetPolicyNotAllowed]);
    }

    #[test]
    fn reports_small_special_limit() {
        let mut assets = Vec::new();
        for id in 1..=13 {
            let mut a = asset(id, 250_000);
            a.policy = ExpensePolicy::SmallBusinessSpecial;
            a.useful_life_years = None;
            a.method = None;
            a.accumulated_depreciation_account_code = None;
            assets.push(a);
        }
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &assets, &[]);
        assert_eq!(
            codes(&issues),
            vec![VerifyCode::AssetSmallSpecialLimitExceeded]
        );
    }

    #[test]
    fn reports_depreciation_errors() {
        let asset = asset(1, 400_000);
        let mut posts = posts_for(&asset, &[2025]);
        posts[0].entry.depreciation = Yen::new(150_000);
        posts[0].entry.closing_book_value = Yen::new(250_000);
        let issues = verify_asset_records(
            &accounts(),
            &fiscal_years(),
            std::slice::from_ref(&asset),
            &posts,
        );
        assert!(codes(&issues).contains(&VerifyCode::DepreciationMismatch));

        let mut missing_journal = posts_for(&asset, &[2025]);
        missing_journal[0].journal_id = None;
        let issues = verify_asset_records(
            &accounts(),
            &fiscal_years(),
            std::slice::from_ref(&asset),
            &missing_journal,
        );
        assert!(codes(&issues).contains(&VerifyCode::DepreciationJournalMissing));

        let mut unknown_year = posts_for(&asset, &[2025]);
        unknown_year[0].entry.fiscal_year = year(2024);
        let issues = verify_asset_records(
            &accounts(),
            &fiscal_years(),
            std::slice::from_ref(&asset),
            &unknown_year,
        );
        assert!(codes(&issues).contains(&VerifyCode::DepreciationUnknownFiscalYear));

        let orphan = posts_for(&asset, &[2025]);
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[], &orphan);
        assert!(codes(&issues).contains(&VerifyCode::DepreciationOrphan));

        let mut over = posts_for(&asset, &[2025]);
        over[0].entry.depreciation = Yen::new(400_000);
        over[0].entry.closing_book_value = Yen::ZERO;
        let issues = verify_asset_records(&accounts(), &fiscal_years(), &[asset], &over);
        assert!(codes(&issues).contains(&VerifyCode::DepreciationOverDepreciated));
    }
}
