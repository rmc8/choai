use serde::Serialize;

/// 税定数・計算結果に付ける出典メタデータ。
///
/// `checked` は法律の施行日ではなく、その値・URL を一次情報で確認した日。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SourceRef {
    /// 法令名・条文（例: `"所得税法第86条"`）。
    pub law: &'static str,
    /// 一次情報の URL。
    pub url: &'static str,
    /// 確認日（`"YYYY-MM-DD"`）。
    pub checked: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_source_ref_fields() {
        let source = SourceRef {
            law: "所得税法第86条",
            url: "https://laws.e-gov.go.jp/",
            checked: "2026-12-01",
        };
        let value = serde_json::to_value(source).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "law": "所得税法第86条",
                "url": "https://laws.e-gov.go.jp/",
                "checked": "2026-12-01",
            })
        );
    }
}
