use crate::ledger::{Account, AccountCategory, LedgerError};
use crate::{IsoDate, TaxYear, Yen};

use super::types::{DepreciationMethod, ExpensePolicy, FixedAsset, NewFixedAsset};

/// 少額な減価償却資産の取得価額の上限（未満）。10 万円。
pub const SMALL_AMOUNT_LIMIT: i64 = 100_000;
/// 少額減価償却資産の特例の年上限。300 万円。
pub const SMALL_SPECIAL_LIMIT: i64 = 3_000_000;

const SMALL_SPECIAL_THRESHOLD_BEFORE_2026: i64 = 300_000;
const SMALL_SPECIAL_THRESHOLD_FROM_2026: i64 = 400_000;

/// 少額減価償却資産の特例の取得価額上限（未満）。取得日で決まる。
///
/// 2026-04-01 以後取得: 400,000 円未満、それ以前: 300,000 円未満。
/// 2029-04-01 以後取得は適用期限（令和11年3月31日）を過ぎているため `PolicyNotAllowed`。
///
/// # Errors
///
/// 適用期限を過ぎた取得日の場合。
pub fn small_special_threshold(acquisition_date: &IsoDate) -> Result<Yen, LedgerError> {
    if acquisition_date.as_str() > "2029-03-31" {
        return Err(LedgerError::PolicyNotAllowed {
            policy: ExpensePolicy::SmallBusinessSpecial,
            reason: "少額減価償却資産の特例の適用期限（令和11年3月31日）を過ぎています",
        });
    }
    if acquisition_date.as_str() < "2026-04-01" {
        Ok(Yen::new(SMALL_SPECIAL_THRESHOLD_BEFORE_2026))
    } else {
        Ok(Yen::new(SMALL_SPECIAL_THRESHOLD_FROM_2026))
    }
}

/// 入力の検証（科目の存在・区分、取得日、償却方法の可否、少額資産の範囲）。
///
/// # Errors
///
/// 名称・取得価額・耐用年数・日付・償却方法・少額要件・勘定科目の違反。
pub fn validate_asset(input: &NewFixedAsset, accounts: &[Account]) -> Result<(), LedgerError> {
    let name_len = input.name.chars().count();
    if !(1..=128).contains(&name_len) || input.name.trim().is_empty() {
        return Err(LedgerError::InvalidAssetName);
    }
    if input.acquisition_cost.as_i64() <= 0 {
        return Err(LedgerError::InvalidAcquisitionCost(input.acquisition_cost));
    }
    if input.service_start_date < input.acquisition_date {
        return Err(LedgerError::InvalidServiceStartDate);
    }
    if input.acquisition_date.as_str() < "2007-04-01" {
        return Err(LedgerError::UnsupportedAcquisitionDate(
            input.acquisition_date.clone(),
        ));
    }

    if input.is_short_life && input.policy != ExpensePolicy::ImmediateExpense {
        return Err(LedgerError::PolicyNotAllowed {
            policy: input.policy,
            reason: "使用可能期間が1年未満の資産は少額な減価償却資産として処理します",
        });
    }
    if input.is_for_leasing && input.policy != ExpensePolicy::Depreciable {
        return Err(LedgerError::PolicyNotAllowed {
            policy: input.policy,
            reason: "貸付けの用に供する資産には少額資産・少額特例を適用できません",
        });
    }

    match input.policy {
        ExpensePolicy::Depreciable => validate_depreciable(input)?,
        ExpensePolicy::ImmediateExpense => {
            if !input.is_short_life && input.acquisition_cost.as_i64() >= SMALL_AMOUNT_LIMIT {
                return Err(LedgerError::PolicyNotAllowed {
                    policy: input.policy,
                    reason: "10万円未満または使用可能期間1年未満の資産ではありません",
                });
            }
        }
        ExpensePolicy::SmallBusinessSpecial => {
            if input.acquisition_cost.as_i64() < SMALL_AMOUNT_LIMIT {
                return Err(LedgerError::PolicyNotAllowed {
                    policy: input.policy,
                    reason: "10万円未満の資産は少額な減価償却資産として処理します",
                });
            }
            let threshold = small_special_threshold(&input.acquisition_date)?;
            if input.acquisition_cost >= threshold {
                return Err(LedgerError::SmallSpecialThresholdExceeded {
                    cost: input.acquisition_cost,
                    threshold,
                });
            }
        }
    }

    if input.policy != ExpensePolicy::Depreciable
        && (input.useful_life_years.is_some() || input.method.is_some())
    {
        return Err(LedgerError::PolicyNotAllowed {
            policy: input.policy,
            reason: "通常の減価償却以外は耐用年数・償却方法を指定できません",
        });
    }

    validate_account(accounts, &input.asset_account_code, AccountCategory::Asset)?;
    validate_account(
        accounts,
        &input.depreciation_expense_account_code,
        AccountCategory::Expense,
    )?;
    if let Some(code) = &input.accumulated_depreciation_account_code {
        if input.policy != ExpensePolicy::Depreciable {
            return Err(LedgerError::PolicyNotAllowed {
                policy: input.policy,
                reason: "通常の減価償却以外は減価償却累計額を指定できません",
            });
        }
        validate_account(accounts, code, AccountCategory::Asset)?;
        if code == &input.asset_account_code {
            return Err(LedgerError::PolicyNotAllowed {
                policy: input.policy,
                reason: "減価償却累計額は資産勘定と別の科目にしてください",
            });
        }
    }
    Ok(())
}

fn validate_depreciable(input: &NewFixedAsset) -> Result<(), LedgerError> {
    let useful_life = input
        .useful_life_years
        .ok_or(LedgerError::InvalidUsefulLife(0))?;
    if !(super::rates::MIN_USEFUL_LIFE..=super::rates::MAX_USEFUL_LIFE).contains(&useful_life) {
        return Err(LedgerError::InvalidUsefulLife(useful_life));
    }
    let method = input.method.ok_or(LedgerError::PolicyNotAllowed {
        policy: input.policy,
        reason: "償却方法がありません",
    })?;
    if method == DepreciationMethod::DecliningBalance {
        if input.acquisition_date.as_str() < "2012-04-01" {
            return Err(LedgerError::MethodNotAllowed {
                class: input.class,
                method,
            });
        }
        if !input
            .class
            .allows_declining_balance(&input.acquisition_date)
        {
            return Err(LedgerError::MethodNotAllowed {
                class: input.class,
                method,
            });
        }
    }
    if !input.is_for_leasing && input.acquisition_cost.as_i64() < SMALL_AMOUNT_LIMIT {
        return Err(LedgerError::PolicyNotAllowed {
            policy: input.policy,
            reason: "10万円未満の資産は少額な減価償却資産として処理します",
        });
    }
    Ok(())
}

fn validate_account(
    accounts: &[Account],
    code: &str,
    expected: AccountCategory,
) -> Result<(), LedgerError> {
    let account = accounts
        .iter()
        .find(|account| account.code == code)
        .ok_or_else(|| LedgerError::AccountNotFound(code.to_owned()))?;
    if account.category != expected {
        return Err(LedgerError::AccountCategoryMismatch {
            account_code: code.to_owned(),
            expected,
        });
    }
    Ok(())
}

/// 同一年（業務供用年）の `SmallBusinessSpecial` の取得価額合計。
///
/// # Errors
///
/// 合計が `i64` の範囲を超えた場合。
pub fn small_special_total(
    assets: &[FixedAsset],
    service_year: TaxYear,
) -> Result<Yen, LedgerError> {
    let total = Yen::checked_sum(
        assets
            .iter()
            .filter(|asset| {
                asset.policy == ExpensePolicy::SmallBusinessSpecial
                    && asset.service_start_date.year() == service_year.year()
            })
            .map(|asset| asset.acquisition_cost),
    )?;
    Ok(total)
}

/// 同一年の `SmallBusinessSpecial` の合計が 3,000,000 円以下か検証する。
///
/// # Errors
///
/// 合計が 3,000,000 円を超える場合 [`LedgerError::SmallSpecialLimitExceeded`]。
pub fn validate_small_special_limit(
    assets: &[FixedAsset],
    service_year: TaxYear,
) -> Result<(), LedgerError> {
    let total = small_special_total(assets, service_year)?;
    if total.as_i64() > SMALL_SPECIAL_LIMIT {
        return Err(LedgerError::SmallSpecialLimitExceeded {
            service_year: service_year.year(),
            total,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
