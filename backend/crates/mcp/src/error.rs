//! ドメインエラーを MCP のツールエラー（`CallToolResult` の `isError`）に写像する。

use std::fmt;

use rmcp::model::CallToolResult;

/// ツールハンドラの戻り値。`Err` は `isError: true` のツール結果として返る。
pub(crate) type ToolResult = Result<CallToolResult, CallToolResult>;

/// ツールエラーの `CallToolResult` を作る（成功封筒は付けない）。
pub(crate) fn failure(code: &str, message: impl Into<String>) -> CallToolResult {
    CallToolResult::structured_error(serde_json::json!({
        "error": {
            "code": code,
            "message": message.into(),
        }
    }))
}

/// ドメインエラー（検証・計算・保存）をツールエラーに写像する。
pub(crate) fn domain_error(error: &(impl fmt::Display + ?Sized)) -> CallToolResult {
    failure("validation_error", error.to_string())
}

/// ストアエラーをツールエラーに写像する（内部詳細は日本語の既存メッセージに従う）。
pub(crate) fn store_error(error: &(impl fmt::Display + ?Sized)) -> CallToolResult {
    failure("store_error", error.to_string())
}
