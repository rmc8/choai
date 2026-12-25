use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::KernelError;

/// ISO 8601 の日付（`YYYY-MM-DD`）。暦として妥当な日のみ構築できる。
///
/// ゼロ埋め固定長のため、文字列比較と日付順が一致する。
/// 時刻・タイムゾーン・日数の加減算は持たない（日付クレートを持ち込まない方針）。
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IsoDate(String);

impl IsoDate {
    /// 形式（`YYYY-MM-DD`）と暦（うるう年を含む）を検証して作る。
    ///
    /// # Errors
    ///
    /// 形式が `YYYY-MM-DD` でない、または存在しない日付のとき
    /// [`KernelError::InvalidDate`] を返す。
    pub fn new(value: &str) -> Result<Self, KernelError> {
        let bytes = value.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(KernelError::InvalidDate(value.to_owned()));
        }
        let year = parse_ascii_u32(&bytes[0..4])
            .ok_or_else(|| KernelError::InvalidDate(value.to_owned()))?;
        let month = parse_ascii_u32(&bytes[5..7])
            .ok_or_else(|| KernelError::InvalidDate(value.to_owned()))?;
        let day = parse_ascii_u32(&bytes[8..10])
            .ok_or_else(|| KernelError::InvalidDate(value.to_owned()))?;
        if !(1..=9999).contains(&year)
            || !(1..=12).contains(&month)
            || day == 0
            || day > days_in_month(year, month)
        {
            return Err(KernelError::InvalidDate(value.to_owned()));
        }
        Ok(Self(value.to_owned()))
    }

    /// 文字列表現（`YYYY-MM-DD`）を返す。
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// 西暦年（`1..=9999`）を返す。`IsoDate` の不変条件により必ず成功する。
    #[must_use]
    pub fn year(&self) -> i32 {
        let bytes = self.0.as_bytes();
        let mut year = 0_i32;
        for &byte in &bytes[0..4] {
            year = year * 10 + i32::from(byte - b'0');
        }
        year
    }

    /// 月（`1..=12`）を返す。`IsoDate` の不変条件により必ず成功する。
    #[must_use]
    pub fn month(&self) -> u8 {
        let bytes = self.0.as_bytes();
        (bytes[5] - b'0') * 10 + (bytes[6] - b'0')
    }
}

impl fmt::Display for IsoDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

fn parse_ascii_u32(bytes: &[u8]) -> Option<u32> {
    let mut value = 0_u32;
    for &byte in bytes {
        if !byte.is_ascii_digit() {
            return None;
        }
        value = value * 10 + u32::from(byte - b'0');
    }
    Some(value)
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

#[cfg(test)]
mod tests {
    use super::IsoDate;
    use crate::KernelError;

    #[test]
    fn accepts_valid_dates() {
        for value in [
            "2025-02-28",
            "2024-02-29",
            "2026-12-31",
            "2000-02-29",
            "0001-01-01",
        ] {
            let date = IsoDate::new(value).unwrap();
            assert_eq!(date.as_str(), value);
            assert_eq!(date.to_string(), value);
        }
    }

    #[test]
    fn rejects_invalid_dates() {
        for value in [
            "2025-02-29",
            "2100-02-29",
            "2026-13-01",
            "2026-00-10",
            "2026-04-31",
            "2026-1-1",
            "2026-12-24 ",
            "",
            "2026/12/24",
            "0000-01-01",
            "2026-12-2４",
        ] {
            let error = IsoDate::new(value).unwrap_err();
            assert!(matches!(error, KernelError::InvalidDate(message) if message == value));
        }
    }

    #[test]
    fn ord_matches_date_order() {
        let earlier = IsoDate::new("2026-12-24").unwrap();
        let later = IsoDate::new("2026-12-25").unwrap();
        assert!(earlier < later);
    }

    #[test]
    fn month_returns_calendar_month() {
        assert_eq!(IsoDate::new("2025-01-01").unwrap().month(), 1);
        assert_eq!(IsoDate::new("2024-02-29").unwrap().month(), 2);
        assert_eq!(IsoDate::new("2025-12-31").unwrap().month(), 12);
    }

    #[test]
    fn serde_roundtrip_as_string() {
        let date = IsoDate::new("2026-12-24").unwrap();
        let json = serde_json::to_string(&date).unwrap();
        assert_eq!(json, "\"2026-12-24\"");
        let back: IsoDate = serde_json::from_str(&json).unwrap();
        assert_eq!(back, date);
    }
}
