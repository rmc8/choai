//! 金額文字列の解析。

/// 金額文字列を符号付きの円（整数）として解析する。
///
/// 前後空白、カンマ、先頭の `¥`/`￥`、先頭の `+`/`-`/`−`（U+2212）、括弧 `(1,234)`（負）を許容する。
/// 小数・通貨単位付き・全角数字・空欄は拒否する。
pub(super) fn parse_amount(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("金額が空です".to_owned());
    }
    let mut value = trimmed;
    let mut negative = false;
    if let Some(inner) = value.strip_prefix('(').and_then(|v| v.strip_suffix(')')) {
        negative = true;
        value = inner.trim();
    }
    if let Some(rest) = value
        .strip_prefix('-')
        .or_else(|| value.strip_prefix('\u{2212}'))
    {
        if negative {
            return Err("金額の符号が重複しています".to_owned());
        }
        negative = true;
        value = rest.trim();
    } else if let Some(rest) = value.strip_prefix('+') {
        if negative {
            return Err("金額の符号が重複しています".to_owned());
        }
        value = rest.trim();
    }
    if let Some(rest) = value.strip_prefix('¥').or_else(|| value.strip_prefix('￥')) {
        value = rest.trim();
    }
    // 先頭の通貨記号の後に符号が来る形式（¥-1,000）も許容する。
    if !negative {
        if let Some(rest) = value
            .strip_prefix('-')
            .or_else(|| value.strip_prefix('\u{2212}'))
        {
            negative = true;
            value = rest.trim();
        } else if let Some(rest) = value.strip_prefix('+') {
            value = rest.trim();
        }
    }
    if value.is_empty() {
        return Err("金額の数字がありません".to_owned());
    }
    let mut digits = String::with_capacity(value.len());
    let mut prev_comma = true;
    for ch in value.chars() {
        match ch {
            '0'..='9' => {
                digits.push(ch);
                prev_comma = false;
            }
            ',' => {
                if prev_comma {
                    return Err("カンマの位置が不正です".to_owned());
                }
                prev_comma = true;
            }
            _ => return Err(format!("金額に解釈できない文字があります: {ch:?}")),
        }
    }
    if prev_comma {
        return Err("カンマの位置が不正です".to_owned());
    }
    let magnitude: i64 = digits
        .parse()
        .map_err(|_| "金額が大きすぎます".to_owned())?;
    if negative {
        magnitude
            .checked_neg()
            .ok_or_else(|| "金額が大きすぎます".to_owned())
    } else {
        Ok(magnitude)
    }
}

/// 任意空欄を 0 として解析する（出金・入金の 2 列用。負値は拒否しない）。
pub(super) fn parse_optional_amount(raw: &str) -> Result<i64, String> {
    if raw.trim().is_empty() {
        Ok(0)
    } else {
        parse_amount(raw)
    }
}
