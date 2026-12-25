//! `choai` の HTTP API（axum, `/v1`）。
//!
//! Bearer トークン認証、エラー封筒、会計年度・勘定科目・仕訳・監査ログ・決算書の
//! エンドポイントを提供する。SPA 配信（`--static-dir`）・`/mcp` の任意マウント
//! （`--mcp-http`）をここで行い、TLS・バインド・トークン読み込みは `runtime` の責務。

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod api_keys;
pub mod assets_dto;
mod assets_handlers;
mod auth;
mod backup_handlers;
pub mod dto;
pub mod embedded;
pub mod error;
pub mod filing_dto;
mod filing_handlers;
pub mod fx_dto;
mod fx_handlers;
mod handlers;
pub mod securities_dto;
mod securities_handlers;
mod static_site;
pub mod tax_dto;
pub mod tax_extra_dto;
mod tax_handlers;
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, post, put};
use choai_store::Db;
use thiserror::Error;

pub use error::ApiError;

/// リクエスト本文の上限（1 MiB）。
pub const BODY_LIMIT: usize = 1024 * 1024;

/// 取込 API のリクエスト本文の上限（16 MiB）。
pub const IMPORT_BODY_LIMIT: usize = 16 * 1024 * 1024;

/// API 設定のエラー。
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ApiConfigError {
    /// トークンのバイト長が 32〜256 の範囲外。
    #[error("トークンは 32〜256 バイトにしてください: {0} バイト")]
    InvalidTokenLength(usize),
    /// トークンに空白または制御文字が含まれる。
    #[error("トークンに空白または制御文字は使えません")]
    InvalidTokenChar,
}

/// API 設定。トークンはデバッグ出力しない。
#[derive(Clone, PartialEq, Eq)]
pub struct ApiConfig {
    token: String,
}

impl ApiConfig {
    /// トークンを検証して設定を作る。
    ///
    /// # Errors
    ///
    /// トークンが 32〜256 バイトでない、または空白・制御文字を含むとき。
    pub fn new(token: impl Into<String>) -> Result<Self, ApiConfigError> {
        let token = token.into();
        let len = token.len();
        if !(32..=256).contains(&len) {
            return Err(ApiConfigError::InvalidTokenLength(len));
        }
        if token
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control())
        {
            return Err(ApiConfigError::InvalidTokenChar);
        }
        Ok(Self { token })
    }

    pub(crate) fn token(&self) -> &str {
        &self.token
    }
}

impl std::fmt::Debug for ApiConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiConfig")
            .field("token", &"<redacted>")
            .finish()
    }
}

/// ハンドラが共有する状態。
#[derive(Debug, Clone)]
pub struct ApiState {
    /// データベース接続。
    pub db: Arc<Db>,
    /// API 設定。
    pub config: Arc<ApiConfig>,
    /// SPA の静的ファイルを配信するディレクトリ（設定時のみ非 API の GET を公開）。
    pub static_site: Option<Arc<PathBuf>>,
    /// `/mcp` の Streamable HTTP を公開しているか（`/v1/info` で返す）。
    pub mcp_http: bool,
}

impl ApiState {
    /// 状態を作る。
    #[must_use]
    pub fn new(db: Arc<Db>, config: ApiConfig) -> Self {
        Self {
            db,
            config: Arc::new(config),
            static_site: None,
            mcp_http: false,
        }
    }

    /// SPA の静的ファイル配信ディレクトリを設定する。
    #[must_use]
    pub fn with_static_site(mut self, dir: PathBuf) -> Self {
        self.static_site = Some(Arc::new(dir));
        self
    }
}

/// ルーターのオプション（`choai serve` から指定）。
#[derive(Debug, Clone, Default)]
pub struct RouterOptions {
    /// SPA のビルド成果物ディレクトリ。`Some` のとき非 API の GET を認証なしで返す。
    pub static_dir: Option<PathBuf>,
    /// `/mcp` に Streamable HTTP をマウントするか。
    pub mcp_http: bool,
}

/// API として認証対象にするパスか（`/v1/*` と `/mcp`）。
pub(crate) fn is_api_path(path: &str) -> bool {
    path == "/v1" || path.starts_with("/v1/") || path == "/mcp" || path.starts_with("/mcp/")
}

fn import_routes() -> Router<ApiState> {
    Router::new()
        .route("/v1/import/csv/preview", post(handlers::import_csv_preview))
        .route("/v1/import/csv", post(handlers::import_csv_apply))
        .route(
            "/v1/fx/rates/import",
            post(fx_handlers::import_fx_rates_csv),
        )
        .route("/v1/import/sources", get(handlers::list_import_sources))
        .route("/v1/import/sources/{id}", get(handlers::get_import_source))
        .layer(DefaultBodyLimit::max(IMPORT_BODY_LIMIT))
}

fn filing_fx_backup_routes() -> Router<ApiState> {
    Router::new()
        .route("/v1/filing/mapping", post(filing_handlers::mapping))
        .route(
            "/v1/fx/rates",
            get(fx_handlers::list_fx_rates).post(fx_handlers::create_fx_rate),
        )
        .route("/v1/fx/rates/lookup", get(fx_handlers::lookup_fx_rate))
        .route("/v1/fx/convert", post(fx_handlers::convert_fx))
        .route("/v1/backup", post(backup_handlers::create_backup))
        .route("/v1/export/json", get(backup_handlers::export_json))
        .route("/v1/export/csv", get(backup_handlers::export_csv))
}

fn assets_routes() -> Router<ApiState> {
    Router::new()
        .route(
            "/v1/assets",
            get(assets_handlers::list_assets).post(assets_handlers::create_asset),
        )
        .route(
            "/v1/assets/{id}",
            get(assets_handlers::get_asset)
                .put(assets_handlers::update_asset)
                .delete(assets_handlers::delete_asset),
        )
        .route(
            "/v1/assets/{id}/schedule",
            get(assets_handlers::asset_schedule),
        )
        .route(
            "/v1/depreciation/posts",
            get(assets_handlers::list_depreciation_posts),
        )
        .route(
            "/v1/depreciation/post",
            post(assets_handlers::post_depreciation),
        )
}

fn ledger_routes() -> Router<ApiState> {
    Router::new()
        .route(
            "/v1/fiscal-years",
            get(handlers::list_fiscal_years).post(handlers::create_fiscal_year),
        )
        .route(
            "/v1/fiscal-years/{year}",
            get(handlers::get_fiscal_year).patch(handlers::update_fiscal_year),
        )
        .route(
            "/v1/accounts",
            get(handlers::list_accounts).post(handlers::create_account),
        )
        .route(
            "/v1/accounts/{code}",
            get(handlers::get_account)
                .patch(handlers::update_account)
                .delete(handlers::delete_account),
        )
        .route(
            "/v1/journals",
            get(handlers::list_journals).post(handlers::create_journal),
        )
        .route(
            "/v1/journals/{id}",
            get(handlers::get_journal)
                .patch(handlers::update_journal)
                .delete(handlers::delete_journal),
        )
        .route("/v1/journals/{id}/audit", get(handlers::journal_audit))
        .route("/v1/reports/trial-balance", get(handlers::trial_balance))
        .route("/v1/reports/pl", get(handlers::profit_and_loss))
        .route("/v1/reports/bs", get(handlers::balance_sheet))
        .route("/v1/reports/general-ledger", get(handlers::general_ledger))
        .route("/v1/reports/journal-book", get(handlers::journal_book))
        .route("/v1/tax/income", post(tax_handlers::calculate_income))
        .route(
            "/v1/tax/foreign-credit",
            post(tax_handlers::calculate_foreign_credit),
        )
        .route(
            "/v1/tax/consumption",
            post(tax_handlers::calculate_consumption),
        )
        .route("/v1/tax/resident", post(tax_handlers::calculate_resident))
        .route("/v1/tax/furusato-limit", post(tax_handlers::furusato_limit))
        .route(
            "/v1/tax/housing-loan-credit",
            post(tax_handlers::housing_loan_credit),
        )
}

fn securities_routes() -> Router<ApiState> {
    Router::new()
        .route(
            "/v1/tax/securities",
            post(securities_handlers::calculate_securities_tax),
        )
        .route("/v1/verify", get(securities_handlers::verify))
        .route(
            "/v1/securities/accounts",
            get(securities_handlers::list_accounts).post(securities_handlers::create_account),
        )
        .route(
            "/v1/securities/accounts/{id}",
            get(securities_handlers::get_account).delete(securities_handlers::delete_account),
        )
        .route(
            "/v1/securities/instruments",
            get(securities_handlers::list_instruments).post(securities_handlers::create_instrument),
        )
        .route(
            "/v1/securities/instruments/{id}",
            get(securities_handlers::get_instrument).delete(securities_handlers::delete_instrument),
        )
        .route(
            "/v1/securities/transactions",
            get(securities_handlers::list_transactions)
                .post(securities_handlers::create_transaction),
        )
        .route(
            "/v1/securities/transactions/{id}",
            get(securities_handlers::get_transaction)
                .delete(securities_handlers::delete_transaction),
        )
        .route(
            "/v1/securities/income",
            get(securities_handlers::list_income).post(securities_handlers::create_income),
        )
        .route(
            "/v1/securities/income/{id}",
            get(securities_handlers::get_income).delete(securities_handlers::delete_income),
        )
        .route(
            "/v1/securities/rsu-vests",
            get(securities_handlers::list_rsu_vests).post(securities_handlers::create_rsu_vest),
        )
        .route(
            "/v1/securities/rsu-vests/{id}",
            get(securities_handlers::get_rsu_vest).delete(securities_handlers::delete_rsu_vest),
        )
        .route(
            "/v1/securities/loss-carryovers",
            get(securities_handlers::list_loss_carryovers),
        )
        .route(
            "/v1/securities/loss-carryovers/{year}",
            put(securities_handlers::put_loss_carryover)
                .delete(securities_handlers::delete_loss_carryover),
        )
        .route(
            "/v1/securities/foreign-tax-carryovers",
            get(securities_handlers::list_foreign_tax_carryovers),
        )
        .route(
            "/v1/securities/foreign-tax-carryovers/{year}",
            put(securities_handlers::put_foreign_tax_carryover)
                .delete(securities_handlers::delete_foreign_tax_carryover),
        )
}

/// ルーターを構築する。既定（静的配信なし・`/mcp` なし）では `/healthz` 以外のすべてのパスが
/// Bearer 認証の対象。
pub fn router(state: ApiState) -> Router {
    router_with_options(state, RouterOptions::default())
}

/// ルーターをオプション付きで構築する。
pub fn router_with_options(mut state: ApiState, options: RouterOptions) -> Router {
    state.mcp_http = options.mcp_http;
    let state = match options.static_dir {
        Some(dir) => state.with_static_site(dir),
        None => state,
    };
    let has_static = state.static_site.is_some();
    let mut app = Router::new()
        .route("/healthz", get(handlers::healthz))
        .route("/v1/info", get(handlers::server_info))
        .route(
            "/v1/api-keys",
            get(api_keys::list_api_keys).post(api_keys::create_api_key),
        )
        .route("/v1/api-keys/{id}", delete(api_keys::delete_api_key))
        .merge(ledger_routes())
        .merge(assets_routes())
        .merge(securities_routes())
        .merge(filing_fx_backup_routes())
        .merge(import_routes());
    if options.mcp_http {
        app = app.route_service("/mcp", choai_mcp::http_service(Arc::clone(&state.db)));
    }
    let app = if has_static {
        app.fallback(static_site::fallback)
    } else {
        app.fallback(handlers::fallback)
    };
    app.layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            auth::require_bearer,
        ))
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(state)
}

/// 構築済みルーターを `listener` で配信する。終了まで戻らない。
///
/// # Errors
///
/// サーバーの起動・実行に失敗したとき。
pub async fn serve(listener: tokio::net::TcpListener, state: ApiState) -> std::io::Result<()> {
    axum::serve(listener, router(state)).await
}

/// オプション付きのルーターを `listener` で配信する。終了まで戻らない。
///
/// # Errors
///
/// サーバーの起動・実行に失敗したとき。
pub async fn serve_with_options(
    listener: tokio::net::TcpListener,
    state: ApiState,
    options: RouterOptions,
) -> std::io::Result<()> {
    axum::serve(listener, router_with_options(state, options)).await
}
