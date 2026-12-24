use serde::{Deserialize, Serialize};

use crate::ledger::LedgerError;
use crate::{IsoDate, TaxYear};

/// 会計年度の状態。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FiscalYearStatus {
    /// 書き込み可能。
    Open,
    /// 書き込み不可。
    Closed,
}

impl FiscalYearStatus {
    /// `DB` / `JSON` 用の小文字表現。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Closed => "closed",
        }
    }

    /// 小文字表現から引く。未知の値は `None`。
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "open" => Some(Self::Open),
            "closed" => Some(Self::Closed),
            _ => None,
        }
    }
}

/// 会計年度（暦年）。`year` は `1..=9999`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FiscalYear {
    /// 西暦年（税年と同じ）。
    pub year: TaxYear,
    /// 状態。
    pub status: FiscalYearStatus,
}

impl FiscalYear {
    /// 会計年度を作る。
    #[must_use]
    pub const fn new(year: TaxYear, status: FiscalYearStatus) -> Self {
        Self { year, status }
    }
}

/// 会計年度の期間（`year-01-01` 〜 `year-12-31`）を返す。
///
/// # Errors
///
/// 日付の構築に失敗した場合（`TaxYear` の範囲では起こらない）。
pub fn fiscal_year_bounds(year: TaxYear) -> Result<(IsoDate, IsoDate), LedgerError> {
    let start = IsoDate::new(&format!("{:04}-01-01", year.year()))?;
    let end = IsoDate::new(&format!("{:04}-12-31", year.year()))?;
    Ok((start, end))
}

/// 日付の属する会計年度（暦年）を返す。
///
/// # Errors
///
/// 西暦年を `TaxYear` にできない場合（`IsoDate` の範囲では起こらない）。
pub fn fiscal_year_of(date: &IsoDate) -> Result<TaxYear, LedgerError> {
    TaxYear::new(date.year()).map_err(LedgerError::Kernel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_are_calendar_year() {
        let year = TaxYear::new(2025).unwrap();
        let (start, end) = fiscal_year_bounds(year).unwrap();
        assert_eq!(start.as_str(), "2025-01-01");
        assert_eq!(end.as_str(), "2025-12-31");
    }

    #[test]
    fn fiscal_year_of_date() {
        let date = IsoDate::new("2024-02-29").unwrap();
        assert_eq!(fiscal_year_of(&date).unwrap().year(), 2024);
    }

    #[test]
    fn status_roundtrips() {
        assert_eq!(
            FiscalYearStatus::parse("open"),
            Some(FiscalYearStatus::Open)
        );
        assert_eq!(
            FiscalYearStatus::parse("closed"),
            Some(FiscalYearStatus::Closed)
        );
        assert_eq!(FiscalYearStatus::parse("other"), None);
    }
}
