//! CSV の日付文字列の解析。

use crate::IsoDate;

/// 西暦の日付文字列を解析する。
///
/// 対応形式: `YYYY-MM-DD` / `YYYY/MM/DD` / `YYYY年M月D日` / `YYYYMMDD`。
/// 和暦・2 桁年・時刻付きは拒否する。
pub(super) fn parse_csv_date(raw: &str) -> Result<IsoDate, String> {
    let value = raw.trim();
    if value.is_empty() {
        return Err("日付が空です".to_owned());
    }
    if value.starts_with('令')
        || value.starts_with('平')
        || value.starts_with('昭')
        || value.starts_with('大')
        || value.starts_with('明')
    {
        return Err("和暦の日付は未対応です（西暦で指定してください）".to_owned());
    }
    let (year, month, day): (&str, &str, &str) = if value.contains('-') {
        let parts: Vec<&str> = value.split('-').collect();
        if parts.len() != 3 {
            return Err(format!("日付の形式が不正です: {value}"));
        }
        (parts[0], parts[1], parts[2])
    } else if value.contains('/') {
        let parts: Vec<&str> = value.split('/').collect();
        if parts.len() != 3 {
            return Err(format!("日付の形式が不正です: {value}"));
        }
        (parts[0], parts[1], parts[2])
    } else if value.contains('年') || value.contains('月') || value.contains('日') {
        let (year, rest) = value
            .split_once('年')
            .ok_or_else(|| format!("日付の形式が不正です: {value}"))?;
        let (month, rest) = rest
            .split_once('月')
            .ok_or_else(|| format!("日付の形式が不正です: {value}"))?;
        let day = rest
            .strip_suffix('日')
            .ok_or_else(|| format!("日付の形式が不正です: {value}"))?;
        (year, month, day)
    } else if value.len() == 8 && value.bytes().all(|byte| byte.is_ascii_digit()) {
        (&value[0..4], &value[4..6], &value[6..8])
    } else {
        return Err(format!("日付の形式が不正です: {value}"));
    };
    let year = parse_year(year).ok_or_else(|| format!("年が不正です: {value}"))?;
    let month = parse_u8(month).ok_or_else(|| format!("月が不正です: {value}"))?;
    let day = parse_u8(day).ok_or_else(|| format!("日が不正です: {value}"))?;
    IsoDate::new(&format!("{year:04}-{month:02}-{day:02}"))
        .map_err(|err| format!("日付が不正です: {value} ({err})"))
}

fn parse_year(value: &str) -> Option<i32> {
    if value.is_empty() || value.len() > 4 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let parsed: i32 = value.parse().ok()?;
    (1000..=9999).contains(&parsed).then_some(parsed)
}

fn parse_u8(value: &str) -> Option<u8> {
    if value.is_empty() || value.len() > 2 || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_four_formats() {
        let expected = IsoDate::new("2025-01-05").unwrap();
        assert_eq!(parse_csv_date("2025-01-05").unwrap(), expected);
        assert_eq!(parse_csv_date(" 2025/1/5 ").unwrap(), expected);
        assert_eq!(parse_csv_date("2025年1月5日").unwrap(), expected);
        assert_eq!(parse_csv_date("20250105").unwrap(), expected);
    }

    #[test]
    fn rejects_invalid_and_era() {
        assert!(parse_csv_date("").is_err());
        assert!(parse_csv_date("令和7年1月5日").is_err());
        assert!(parse_csv_date("2025-02-30").is_err());
        assert!(parse_csv_date("25/1/5").is_err());
        assert!(parse_csv_date("2025-01-05T00:00:00").is_err());
    }
}
