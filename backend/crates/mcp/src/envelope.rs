//! ツール出力の封筒（N-11: 概算である旨・前提・出典・免責）。

use choai_core::SourceRef;
use serde::Serialize;
use serde_json::Value;

/// 参照系ツールの前提。
pub(crate) const READ_ASSUMPTIONS: &[&str] =
    &["保存済みレコードの読み取り結果で、再計算・補正はしていません。"];

/// 参照系ツールの免責。
pub(crate) const READ_DISCLAIMER: &str = "本出力は記録の参照結果であり、税務・会計上の助言ではありません。申告前に一次情報と専門家で確認してください。";

/// 下書き登録ツールの前提。
pub(crate) const WRITE_ASSUMPTIONS: &[&str] = &[
    "MCP から登録した仕訳（source = \"mcp\"）です。更新・削除・確定・締めは MCP から行えません。",
];

/// 下書き登録ツールの免責。
pub(crate) const WRITE_DISCLAIMER: &str = "登録内容は人間が UI または API で確認・訂正してから確定してください。税務・会計上の助言ではありません。";

/// すべてのツールが返す封筒。
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ToolEnvelope {
    /// 各ツールの結果。
    pub(crate) result: Value,
    /// 前提。
    pub(crate) assumptions: Vec<String>,
    /// 出典。
    pub(crate) sources: Vec<SourceRef>,
    /// 対象年分（あるツールのみ）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) fiscal_year: Option<i32>,
    /// 免責文言。
    pub(crate) disclaimer: String,
}

impl ToolEnvelope {
    /// 参照系ツールの封筒を作る（`sources` は空、標準の前提・免責）。
    pub(crate) fn read<T: Serialize>(
        result: &T,
        fiscal_year: Option<i32>,
    ) -> Result<Self, serde_json::Error> {
        Self::build(
            result,
            READ_ASSUMPTIONS.iter().map(|s| (*s).to_owned()).collect(),
            Vec::new(),
            READ_DISCLAIMER.to_owned(),
            fiscal_year,
        )
    }

    /// 下書き登録ツールの封筒を作る。
    pub(crate) fn write<T: Serialize>(
        result: &T,
        fiscal_year: Option<i32>,
    ) -> Result<Self, serde_json::Error> {
        Self::build(
            result,
            WRITE_ASSUMPTIONS.iter().map(|s| (*s).to_owned()).collect(),
            Vec::new(),
            WRITE_DISCLAIMER.to_owned(),
            fiscal_year,
        )
    }

    /// 計算系ツールの封筒を作る（コア結果の前提・出典・免責をそのまま使う）。
    pub(crate) fn calculated<T: Serialize>(
        result: &T,
        assumptions: Vec<String>,
        sources: Vec<SourceRef>,
        disclaimer: &str,
        fiscal_year: Option<i32>,
    ) -> Result<Self, serde_json::Error> {
        Self::build(
            result,
            assumptions,
            sources,
            disclaimer.to_owned(),
            fiscal_year,
        )
    }

    fn build<T: Serialize>(
        result: &T,
        assumptions: Vec<String>,
        sources: Vec<SourceRef>,
        disclaimer: String,
        fiscal_year: Option<i32>,
    ) -> Result<Self, serde_json::Error> {
        Ok(Self {
            result: serde_json::to_value(result)?,
            assumptions,
            sources,
            fiscal_year,
            disclaimer,
        })
    }
}
