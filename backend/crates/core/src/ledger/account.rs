use serde::{Deserialize, Serialize};

use crate::ledger::LedgerError;

/// 勘定科目の区分。コードの先頭桁と一致する（1=資産, 2=負債, 3=純資産, 4=収益, 5=費用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AccountCategory {
    /// 資産。
    Asset,
    /// 負債。
    Liability,
    /// 純資産。
    Equity,
    /// 収益。
    Revenue,
    /// 費用。
    Expense,
}

impl AccountCategory {
    /// `DB` / `JSON` 用の小文字表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Asset => "asset",
            Self::Liability => "liability",
            Self::Equity => "equity",
            Self::Revenue => "revenue",
            Self::Expense => "expense",
        }
    }

    /// 小文字表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "asset" => Some(Self::Asset),
            "liability" => Some(Self::Liability),
            "equity" => Some(Self::Equity),
            "revenue" => Some(Self::Revenue),
            "expense" => Some(Self::Expense),
            _ => None,
        }
    }

    const fn code_prefix(self) -> u8 {
        match self {
            Self::Asset => b'1',
            Self::Liability => b'2',
            Self::Equity => b'3',
            Self::Revenue => b'4',
            Self::Expense => b'5',
        }
    }
}

/// 勘定科目。コードは 4 桁 `[1-5][0-9]{3}`、名前は 1〜64 文字。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// 勘定科目コード（4 桁。先頭桁は区分に対応）。
    pub code: String,
    /// 勘定科目名。
    pub name: String,
    /// 区分。
    pub category: AccountCategory,
}

impl Account {
    /// 検証して作る。
    ///
    /// # Errors
    ///
    /// コードが 4 桁 `[1-5][0-9]{3}` でない、先頭桁と区分が一致しない場合は
    /// [`LedgerError::InvalidAccountCode`]、
    /// 名前が 1〜64 文字でない・空白のみの場合は [`LedgerError::InvalidAccountName`] を返す。
    pub fn new(
        code: impl Into<String>,
        name: impl Into<String>,
        category: AccountCategory,
    ) -> Result<Self, LedgerError> {
        let code = code.into();
        let name = name.into();
        validate_account_code(&code, category)?;
        let len = name.chars().count();
        if !(1..=64).contains(&len) || name.trim().is_empty() {
            return Err(LedgerError::InvalidAccountName(name));
        }
        Ok(Self {
            code,
            name,
            category,
        })
    }
}

/// 勘定科目コードの形式と区分の一致を検証する。
///
/// # Errors
///
/// コードが 4 桁の ASCII 数字でない、または先頭桁と区分が一致しないとき。
pub(crate) fn validate_account_code(
    code: &str,
    category: AccountCategory,
) -> Result<(), LedgerError> {
    let bytes = code.as_bytes();
    let valid_shape = bytes.len() == 4
        && bytes[0].is_ascii_digit()
        && bytes[1].is_ascii_digit()
        && bytes[2].is_ascii_digit()
        && bytes[3].is_ascii_digit()
        && (b'1'..=b'5').contains(&bytes[0]);
    if !valid_shape || bytes[0] != category.code_prefix() {
        return Err(LedgerError::InvalidAccountCode(code.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_account() {
        let account = Account::new("1001", "現金", AccountCategory::Asset).unwrap();
        assert_eq!(account.code, "1001");
        assert_eq!(account.category, AccountCategory::Asset);
    }

    #[test]
    fn rejects_bad_codes() {
        assert!(matches!(
            Account::new("100", "現金", AccountCategory::Asset),
            Err(LedgerError::InvalidAccountCode(_))
        ));
        assert!(matches!(
            Account::new("6000", "その他", AccountCategory::Asset),
            Err(LedgerError::InvalidAccountCode(_))
        ));
        assert!(matches!(
            Account::new("2001", "借入金", AccountCategory::Asset),
            Err(LedgerError::InvalidAccountCode(_))
        ));
        assert!(matches!(
            Account::new("1a01", "現金", AccountCategory::Asset),
            Err(LedgerError::InvalidAccountCode(_))
        ));
    }

    #[test]
    fn rejects_bad_names() {
        assert!(matches!(
            Account::new("1001", "", AccountCategory::Asset),
            Err(LedgerError::InvalidAccountName(_))
        ));
        assert!(matches!(
            Account::new("1001", "   ", AccountCategory::Asset),
            Err(LedgerError::InvalidAccountName(_))
        ));
        let too_long = "あ".repeat(65);
        assert!(matches!(
            Account::new("1001", too_long, AccountCategory::Asset),
            Err(LedgerError::InvalidAccountName(_))
        ));
    }

    #[test]
    fn category_roundtrips() {
        for category in [
            AccountCategory::Asset,
            AccountCategory::Liability,
            AccountCategory::Equity,
            AccountCategory::Revenue,
            AccountCategory::Expense,
        ] {
            assert_eq!(AccountCategory::parse(category.as_str()), Some(category));
        }
        assert_eq!(AccountCategory::parse("unknown"), None);
    }
}
