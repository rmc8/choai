use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::ledger::{Account, LedgerError};
use crate::{TaxYear, Yen};

/// 貸借の向き。`JSON` / DB では `"debit"` / `"credit"`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Side {
    /// 借方。
    Debit,
    /// 貸方。
    Credit,
}

impl Side {
    /// `DB` / `JSON` 用の小文字表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Debit => "debit",
            Self::Credit => "credit",
        }
    }

    /// 小文字表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "debit" => Some(Self::Debit),
            "credit" => Some(Self::Credit),
            _ => None,
        }
    }
}

/// 期首残高。金額は正、1 年度 1 科目 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningBalance {
    /// 会計年度。
    pub fiscal_year: TaxYear,
    /// 勘定科目コード。
    pub account_code: String,
    /// 借方か貸方か。
    pub side: Side,
    /// 金額（正）。
    pub amount: Yen,
}

impl OpeningBalance {
    /// 借方正の符号付き金額（`Debit` は +、`Credit` は −）。
    ///
    /// # Errors
    ///
    /// 金額が正でない場合は [`LedgerError::NonPositiveAmount`]、
    /// 符号反転がオーバーフローする場合は [`LedgerError::Kernel`]。
    pub fn signed(&self) -> Result<Yen, LedgerError> {
        if self.amount.as_i64() <= 0 {
            return Err(LedgerError::NonPositiveAmount(self.amount));
        }
        match self.side {
            Side::Debit => Ok(self.amount),
            Side::Credit => Yen::ZERO
                .checked_sub(self.amount)
                .map_err(LedgerError::Kernel),
        }
    }
}

/// 年単位の期首残高を検証する。
///
/// 金額 > 0、科目コードの重複なし、科目の存在、会計年度の一致、貸借合計の一致を確認する。
///
/// # Errors
///
/// 検証に失敗した場合。科目が無い場合は [`LedgerError::AccountNotFound`]、
/// 貸借不一致は [`LedgerError::OpeningUnbalanced`]。
pub fn validate_opening_balances(
    accounts: &[Account],
    balances: &[OpeningBalance],
) -> Result<(), LedgerError> {
    let account_codes: HashSet<&str> = accounts.iter().map(|a| a.code.as_str()).collect();
    let mut seen: HashSet<&str> = HashSet::with_capacity(balances.len());
    let mut debit = Yen::ZERO;
    let mut credit = Yen::ZERO;
    let mut year: Option<TaxYear> = None;

    for balance in balances {
        if balance.amount.as_i64() <= 0 {
            return Err(LedgerError::NonPositiveAmount(balance.amount));
        }
        if !seen.insert(balance.account_code.as_str()) {
            return Err(LedgerError::DuplicateOpeningBalance(
                balance.account_code.clone(),
            ));
        }
        if !account_codes.contains(balance.account_code.as_str()) {
            return Err(LedgerError::AccountNotFound(balance.account_code.clone()));
        }
        if let Some(expected) = year {
            if expected != balance.fiscal_year {
                return Err(LedgerError::OpeningFiscalYearMismatch {
                    expected: expected.year(),
                    actual: balance.fiscal_year.year(),
                });
            }
        } else {
            year = Some(balance.fiscal_year);
        }
        match balance.side {
            Side::Debit => {
                debit = debit
                    .checked_add(balance.amount)
                    .map_err(LedgerError::Kernel)?;
            }
            Side::Credit => {
                credit = credit
                    .checked_add(balance.amount)
                    .map_err(LedgerError::Kernel)?;
            }
        }
    }

    if debit != credit {
        return Err(LedgerError::OpeningUnbalanced { debit, credit });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::AccountCategory;

    fn accounts() -> Vec<Account> {
        vec![
            Account::new("1001", "現金", AccountCategory::Asset).unwrap(),
            Account::new("3001", "元入金", AccountCategory::Equity).unwrap(),
        ]
    }

    fn balance(year: i32, code: &str, side: Side, amount: i64) -> OpeningBalance {
        OpeningBalance {
            fiscal_year: TaxYear::new(year).unwrap(),
            account_code: code.to_owned(),
            side,
            amount: Yen::new(amount),
        }
    }

    #[test]
    fn accepts_balanced_openings() {
        let balances = [
            balance(2025, "1001", Side::Debit, 100_000),
            balance(2025, "3001", Side::Credit, 100_000),
        ];
        assert!(validate_opening_balances(&accounts(), &balances).is_ok());
    }

    #[test]
    fn rejects_unbalanced_openings() {
        let balances = [
            balance(2025, "1001", Side::Debit, 100_000),
            balance(2025, "3001", Side::Credit, 90_000),
        ];
        assert!(matches!(
            validate_opening_balances(&accounts(), &balances),
            Err(LedgerError::OpeningUnbalanced { .. })
        ));
    }

    #[test]
    fn rejects_unknown_duplicate_and_non_positive() {
        let unknown = [balance(2025, "1002", Side::Debit, 1)];
        assert!(matches!(
            validate_opening_balances(&accounts(), &unknown),
            Err(LedgerError::AccountNotFound(_))
        ));

        let duplicate = [
            balance(2025, "1001", Side::Debit, 1),
            balance(2025, "1001", Side::Debit, 1),
        ];
        assert!(matches!(
            validate_opening_balances(&accounts(), &duplicate),
            Err(LedgerError::DuplicateOpeningBalance(_))
        ));

        let zero = [balance(2025, "1001", Side::Debit, 0)];
        assert!(matches!(
            validate_opening_balances(&accounts(), &zero),
            Err(LedgerError::NonPositiveAmount(_))
        ));
    }

    #[test]
    fn rejects_mixed_years() {
        let mixed = [
            balance(2025, "1001", Side::Debit, 1),
            balance(2026, "3001", Side::Credit, 1),
        ];
        assert!(matches!(
            validate_opening_balances(&accounts(), &mixed),
            Err(LedgerError::OpeningFiscalYearMismatch { .. })
        ));
    }

    #[test]
    fn signed_is_debit_positive() {
        assert_eq!(
            balance(2025, "1001", Side::Debit, 500).signed().unwrap(),
            Yen::new(500)
        );
        assert_eq!(
            balance(2025, "3001", Side::Credit, 500).signed().unwrap(),
            Yen::new(-500)
        );
        assert!(matches!(
            balance(2025, "1001", Side::Debit, 0).signed(),
            Err(LedgerError::NonPositiveAmount(_))
        ));
    }
}
