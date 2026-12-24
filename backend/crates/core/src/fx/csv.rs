use std::collections::HashSet;

use crate::fx::{FxError, RateKind};
use crate::{Currency, IsoDate};

const HEADER: &str = "date,base,quote,kind,numerator,denominator";

/// 正規化 `CSV` の 1 行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateCsvRow {
    /// レートの適用日。
    pub rate_date: IsoDate,
    /// 基準通貨。
    pub base: Currency,
    /// 表示通貨。
    pub quote: Currency,
    /// レート種別。
    pub kind: RateKind,
    /// 分子（正）。
    pub numerator: i64,
    /// 分母（正）。
    pub denominator: i64,
}

/// 正規化 `CSV`（`date,base,quote,kind,numerator,denominator`）を解析する。
///
/// UTF-8、1 行目は固定ヘッダ、2 行目以降は 1 行 1 レート。CRLF と先頭 BOM を許容する。
/// 空行・コメント行・引用符付きセルは受け付けない。1 行でも不正なら行番号（1 始まり）つきで失敗する。
///
/// # Errors
///
/// ヘッダ不一致、列数不一致、日付・通貨・種別・数値の不正、行の重複、
/// レート行なしのいずれかで [`FxError::Csv`] を返す。
pub fn parse_rates_csv(csv: &str) -> Result<Vec<RateCsvRow>, FxError> {
    let mut lines = csv.lines().enumerate();
    let Some((_, first_line)) = lines.next() else {
        return Err(FxError::Csv {
            line: 1,
            message: "ヘッダ行がありません".to_owned(),
        });
    };
    let header = first_line
        .trim()
        .strip_prefix('\u{feff}')
        .unwrap_or_else(|| first_line.trim());
    if header != HEADER {
        return Err(FxError::Csv {
            line: 1,
            message: format!("ヘッダが一致しません（期待値: {HEADER}）"),
        });
    }

    let mut rows = Vec::new();
    let mut seen = HashSet::new();
    for (index, line) in lines {
        let line_number = index + 1;
        if line.trim().is_empty() {
            return Err(FxError::Csv {
                line: line_number,
                message: "空行は受け付けません".to_owned(),
            });
        }
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        if cells.len() != 6 {
            return Err(FxError::Csv {
                line: line_number,
                message: format!("列数は 6 である必要があります（{} 列）", cells.len()),
            });
        }

        let rate_date = IsoDate::new(cells[0]).map_err(|err| FxError::Csv {
            line: line_number,
            message: err.to_string(),
        })?;
        let base = parse_currency(cells[1]).ok_or_else(|| FxError::Csv {
            line: line_number,
            message: format!("base が不正です: {:?}", cells[1]),
        })?;
        let quote = parse_currency(cells[2]).ok_or_else(|| FxError::Csv {
            line: line_number,
            message: format!("quote が不正です: {:?}", cells[2]),
        })?;
        if base != Currency::Usd || quote != Currency::Jpy {
            return Err(FxError::Csv {
                line: line_number,
                message: "V1 は base=USD, quote=JPY のみ受け付けます".to_owned(),
            });
        }
        let kind = RateKind::parse(cells[3]).ok_or_else(|| FxError::Csv {
            line: line_number,
            message: format!("kind が不正です: {:?}", cells[3]),
        })?;
        let numerator = parse_positive_i64(cells[4]).ok_or_else(|| FxError::Csv {
            line: line_number,
            message: format!("numerator が正の整数ではありません: {:?}", cells[4]),
        })?;
        let denominator = parse_positive_i64(cells[5]).ok_or_else(|| FxError::Csv {
            line: line_number,
            message: format!("denominator が正の整数ではありません: {:?}", cells[5]),
        })?;

        let key = (rate_date.clone(), base, quote, kind);
        if !seen.insert(key) {
            return Err(FxError::Csv {
                line: line_number,
                message: "同じ日付・通貨ペア・種別の行が重複しています".to_owned(),
            });
        }
        rows.push(RateCsvRow {
            rate_date,
            base,
            quote,
            kind,
            numerator,
            denominator,
        });
    }
    if rows.is_empty() {
        return Err(FxError::Csv {
            line: 1,
            message: "レート行がありません".to_owned(),
        });
    }
    Ok(rows)
}

fn parse_currency(value: &str) -> Option<Currency> {
    Currency::parse_code(value)
}

fn parse_positive_i64(value: &str) -> Option<i64> {
    let parsed: i64 = value.parse().ok()?;
    (parsed > 0).then_some(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_csv_error(csv: &str, line: usize) {
        let error = parse_rates_csv(csv).unwrap_err();
        assert!(
            matches!(error, FxError::Csv { line: actual, .. } if actual == line),
            "unexpected error: {error:?}"
        );
    }

    #[test]
    fn parses_valid_csv() {
        let csv = "date,base,quote,kind,numerator,denominator\n\
                   2026-12-23,USD,JPY,ttm,16187,100\n\
                   2026-12-24, USD , JPY , ttm , 32373 , 200 \n";
        let rows = parse_rates_csv(csv).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].rate_date, IsoDate::new("2026-12-23").unwrap());
        assert_eq!(rows[0].kind, RateKind::Ttm);
        assert_eq!(rows[0].numerator, 16_187);
        assert_eq!(rows[1].numerator, 32_373);
        assert_eq!(rows[1].denominator, 200);
    }

    #[test]
    fn accepts_crlf_bom_and_no_trailing_newline() {
        let csv = "\u{feff}date,base,quote,kind,numerator,denominator\r\n2026-12-24,USD,JPY,tts,16287,100";
        let rows = parse_rates_csv(csv).unwrap();
        assert_eq!(rows.len(), 1);
    }

    #[test]
    fn rejects_bad_header_and_empty_input() {
        assert_csv_error("", 1);
        assert_csv_error(
            "date,base,quote,kind,numerator\n2026-12-24,USD,JPY,ttm,16187,100",
            1,
        );
        assert_csv_error("date,base,quote,kind,numerator,denominator\n", 1);
    }

    #[test]
    fn rejects_malformed_rows_with_line_numbers() {
        let header = "date,base,quote,kind,numerator,denominator\n";
        assert_csv_error(&format!("{header}\n2026-12-24,USD,JPY,ttm,16187,100"), 2);
        assert_csv_error(&format!("{header}2026-12-24,USD,JPY,ttm,16187"), 2);
        assert_csv_error(&format!("{header}2026-02-29,USD,JPY,ttm,16187,100"), 2);
        assert_csv_error(&format!("{header}2026-12-24,JPY,USD,ttm,16187,100"), 2);
        assert_csv_error(&format!("{header}2026-12-24,USD,JPY,TTM,16187,100"), 2);
        assert_csv_error(
            &format!("{header}2026-12-23,USD,JPY,ttm,16187,100\n2026-12-24,USD,JPY,ttm,-1,100"),
            3,
        );
        assert_csv_error(
            &format!("{header}2026-12-23,USD,JPY,ttm,16187,100\n2026-12-24,USD,JPY,ttm,16187,0"),
            3,
        );
    }

    #[test]
    fn rejects_duplicate_keys_in_file() {
        let csv = "date,base,quote,kind,numerator,denominator\n\
                   2026-12-23,USD,JPY,ttm,16187,100\n\
                   2026-12-23,USD,JPY,ttm,16187,100\n";
        assert_csv_error(csv, 3);
    }
}
