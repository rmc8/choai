//! Streamable HTTP（`/mcp`）用のサービス入口。

use std::sync::Arc;

use choai_store::Db;
use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};

use crate::ChoaiServer;

/// セッションごとに [`ChoaiServer`] を作る Streamable HTTP サービスを返す。
#[must_use]
pub fn http_service(db: Arc<Db>) -> StreamableHttpService<ChoaiServer, LocalSessionManager> {
    StreamableHttpService::new(
        move || Ok(ChoaiServer::new(Arc::clone(&db))),
        Arc::default(),
        StreamableHttpServerConfig::default(),
    )
}
