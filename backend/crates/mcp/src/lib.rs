//! `choai` の MCP サーバー（`rmcp`、stdio）。
//!
//! `core` / `store` の既存関数を呼ぶツールだけを公開する。削除・更新・確定・
//! 会計年度の締めは公開しない。出力はすべて前提・出典・免責の封筒に包む（N-11）。

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod dto;
mod envelope;
mod error;
mod http;
mod tools;

pub use http::http_service;

use std::sync::Arc;

use choai_store::Db;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::model::{Implementation, ServerCapabilities, ServerConfig};
use rmcp::service::ServiceExt;
use rmcp::{ServerHandler, tool_handler};

/// サーバーの instructions（クライアント・モデル向けの注意）。
const INSTRUCTIONS: &str = "choai は日本の確定申告向け会計アプリのローカルデータベースを参照・計算・下書き登録する MCP サーバーです。数値を再計算せず、返された値と前提・出典・免責をそのまま扱ってください。削除・更新・確定・会計年度の締めは行えません。";

/// MCP サーバー本体。`Db` を共有し、ツールルータを持つ。
#[derive(Debug, Clone)]
pub struct ChoaiServer {
    /// データベース接続。
    pub(crate) db: Arc<Db>,
    /// ツールルータ。
    pub(crate) tool_router: ToolRouter<Self>,
}

impl ChoaiServer {
    /// サーバーを作る。
    #[must_use]
    pub fn new(db: Arc<Db>) -> Self {
        Self {
            db,
            tool_router: Self::tool_router(),
        }
    }

    /// 公開しているツール名の一覧を返す。
    #[must_use]
    pub fn tool_names(&self) -> Vec<String> {
        self.tool_router
            .list_all()
            .into_iter()
            .map(|tool| tool.name.into_owned())
            .collect()
    }
}

#[tool_handler]
#[expect(
    clippy::unused_async_trait_impl,
    reason = "tool_handler が生成する非同期ハンドラは同期のツールルータを呼ぶ"
)]
impl ServerHandler for ChoaiServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("choai", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}

/// stdio で MCP サーバーを起動し、接続が閉じるまで待つ。
///
/// # Errors
///
/// 初期化・実行に失敗したとき。
pub async fn serve_stdio(db: Arc<Db>) -> Result<(), String> {
    let service = ChoaiServer::new(db)
        .serve(rmcp::transport::stdio())
        .await
        .map_err(|err| err.to_string())?;
    service.waiting().await.map_err(|err| err.to_string())?;
    Ok(())
}

/// 同期 API（CLI 用）。現在スレッドのランタイムで [`serve_stdio`] を実行する。
///
/// # Errors
///
/// ランタイムの構築・サーバーの実行に失敗したとき。
pub fn run_stdio(db: Db) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|err| err.to_string())?;
    runtime.block_on(serve_stdio(Arc::new(db)))
}
