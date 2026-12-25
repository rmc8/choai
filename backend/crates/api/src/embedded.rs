//! デスクトップ（Tauri）やテスト向けの埋め込みサーバーとトークンファイル。
//!
//! `choai serve` のトークン規則（32 バイト乱数の hex、Unix は 0600、前後空白を除去）を
//! [`TokenFile`] に集約し、専用スレッド + `tokio` ランタイムで `127.0.0.1:0` に
//! サーバーを立ち上げる [`EmbeddedServer`] を提供する。

use std::io::{self, Write as _};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use choai_store::Db;
use thiserror::Error;
use tokio::sync::oneshot;

use crate::{ApiConfig, ApiConfigError, ApiState, RouterOptions, router_with_options};

/// トークンファイルの読み書きのエラー。
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum TokenFileError {
    /// 既存のトークンファイルを読めない。
    #[error("トークンファイルを読めません ({path}): {source}")]
    Read {
        /// 対象パス。
        path: PathBuf,
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// トークンファイルが空。
    #[error("トークンファイルが空です: {path}")]
    Empty {
        /// 対象パス。
        path: PathBuf,
    },
    /// トークンファイルの親ディレクトリが無い。
    #[error("トークンファイルのディレクトリがありません: {path}")]
    ParentMissing {
        /// 対象パス。
        path: PathBuf,
    },
    /// 新規トークンファイルを作成できない。
    #[error("トークンファイルを作成できません ({path}): {source}")]
    Create {
        /// 対象パス。
        path: PathBuf,
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// トークンを書き込めない。
    #[error("トークンを書き込めません: {source}")]
    Write {
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// 乱数を取得できない。
    #[error("乱数を取得できません: {0}")]
    Random(String),
}

/// トークンファイルのパス。値はログ・エラーメッセージに出さない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenFile {
    path: PathBuf,
}

impl TokenFile {
    /// パスを指定して作る。
    #[must_use]
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// 対象パス。
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 既存のトークンを読む。無ければ 32 バイト乱数の hex（64 文字）を生成して
    /// 0600（Unix）で保存する。
    ///
    /// # Errors
    ///
    /// 既存ファイルが読めない・空、親ディレクトリが無い、乱数取得に失敗、または
    /// 新規ファイルの作成・書き込みに失敗したとき。
    pub fn load_or_create(&self) -> Result<String, TokenFileError> {
        if self.path.exists() {
            let raw =
                std::fs::read_to_string(&self.path).map_err(|source| TokenFileError::Read {
                    path: self.path.clone(),
                    source,
                })?;
            let token = raw.trim().to_owned();
            if token.is_empty() {
                return Err(TokenFileError::Empty {
                    path: self.path.clone(),
                });
            }
            return Ok(token);
        }
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
            && !parent.is_dir()
        {
            return Err(TokenFileError::ParentMissing {
                path: self.path.clone(),
            });
        }
        let token = generate_token()?;
        self.write_new(&token)?;
        let mut stderr = io::stderr().lock();
        let _ = writeln!(stderr, "トークンを生成しました: {}", self.path.display());
        Ok(token)
    }

    #[cfg(unix)]
    fn write_new(&self, token: &str) -> Result<(), TokenFileError> {
        use std::os::unix::fs::OpenOptionsExt as _;

        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|source| TokenFileError::Create {
                path: self.path.clone(),
                source,
            })?;
        file.write_all(token.as_bytes())
            .and_then(|()| file.write_all(b"\n"))
            .map_err(|source| TokenFileError::Write { source })
    }

    #[cfg(not(unix))]
    fn write_new(&self, token: &str) -> Result<(), TokenFileError> {
        std::fs::write(&self.path, format!("{token}\n")).map_err(|source| TokenFileError::Create {
            path: self.path.clone(),
            source,
        })
    }
}

fn generate_token() -> Result<String, TokenFileError> {
    use std::fmt::Write as _;

    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|err| TokenFileError::Random(err.to_string()))?;
    let mut token = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(token, "{byte:02x}");
    }
    Ok(token)
}

/// 埋め込みサーバーの起動・終了のエラー。
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum EmbeddedError {
    /// トークンファイルの処理に失敗した。
    #[error(transparent)]
    Token(#[from] TokenFileError),
    /// トークンが API 設定として不正。
    #[error(transparent)]
    Config(#[from] ApiConfigError),
    /// データベースを開けない。
    #[error(transparent)]
    Store(#[from] choai_store::StoreError),
    /// データディレクトリを作成できない。
    #[error("データディレクトリを作成できません ({path}): {source}")]
    CreateDataDir {
        /// 対象パス。
        path: PathBuf,
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// サーバーのランタイムを作れない。
    #[error("サーバーランタイムを作成できません: {source}")]
    Runtime {
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// ループバックにバインドできない。
    #[error("ループバックにバインドできません: {source}")]
    Bind {
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// サーバーが終了エラーを返した。
    #[error("サーバーを実行できません: {source}")]
    Serve {
        /// 原因。
        #[source]
        source: io::Error,
    },
    /// サーバースレッドがアドレス通知前に終了した。
    #[error("サーバースレッドが起動前に終了しました")]
    StartupAborted,
    /// サーバースレッドが panic した。
    #[error("サーバースレッドが異常終了しました")]
    ThreadPanicked,
}

/// 専用スレッドで動く埋め込み HTTP サーバー（`127.0.0.1:0`）。
///
/// トークンは起動時に生成または読み込み、`/v1` の Bearer 認証に使う。
/// 終了は [`EmbeddedServer::shutdown`] を呼ぶ（`Drop` でも通知だけは送る）。
pub struct EmbeddedServer {
    addr: SocketAddr,
    token: String,
    shutdown: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<Result<(), EmbeddedError>>>,
}

impl std::fmt::Debug for EmbeddedServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddedServer")
            .field("addr", &self.addr)
            .field("token", &"<redacted>")
            .field("shutdown", &self.shutdown.is_some())
            .field("thread", &self.thread.is_some())
            .finish()
    }
}

impl EmbeddedServer {
    /// `data_dir` の `choai.db` と `token` を使い、`static_dir` を SPA として配信する
    /// サーバーを `127.0.0.1:0` で開始する。`/mcp` は無効。
    ///
    /// # Errors
    ///
    /// データディレクトリ作成・トークン読み書き・トークン検証・DB オープン・
    /// ループバックバインド・スレッド起動のいずれかに失敗したとき。
    pub fn start(data_dir: &Path, static_dir: &Path) -> Result<Self, EmbeddedError> {
        std::fs::create_dir_all(data_dir).map_err(|source| EmbeddedError::CreateDataDir {
            path: data_dir.to_path_buf(),
            source,
        })?;
        let token = TokenFile::new(data_dir.join("token")).load_or_create()?;
        let config = ApiConfig::new(token.clone())?;
        let db = Db::open(&data_dir.join("choai.db"))?;
        let state = ApiState::new(Arc::new(db), config);
        let options = RouterOptions {
            static_dir: Some(static_dir.to_path_buf()),
            mcp_http: false,
        };
        let router = router_with_options(state, options);

        let (addr_tx, addr_rx) = std::sync::mpsc::channel::<SocketAddr>();
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("choai-http".to_owned())
            .spawn(move || -> Result<(), EmbeddedError> {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                    .map_err(|source| EmbeddedError::Runtime { source })?;
                runtime.block_on(async move {
                    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
                        .await
                        .map_err(|source| EmbeddedError::Bind { source })?;
                    let addr = listener
                        .local_addr()
                        .map_err(|source| EmbeddedError::Bind { source })?;
                    let _ = addr_tx.send(addr);
                    axum::serve(listener, router)
                        .with_graceful_shutdown(async move {
                            let _ = shutdown_rx.await;
                        })
                        .await
                        .map_err(|source| EmbeddedError::Serve { source })
                })
            })
            .map_err(|source| EmbeddedError::Runtime { source })?;

        let Ok(addr) = addr_rx.recv() else {
            return match thread.join() {
                Ok(Err(error)) => Err(error),
                Ok(Ok(())) => Err(EmbeddedError::StartupAborted),
                Err(_) => Err(EmbeddedError::ThreadPanicked),
            };
        };
        {
            let mut stderr = io::stderr().lock();
            let _ = writeln!(stderr, "listening on http://{addr}");
        }
        Ok(Self {
            addr,
            token,
            shutdown: Some(shutdown_tx),
            thread: Some(thread),
        })
    }

    /// 割り当てられた待受アドレス。
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// `/v1` の Bearer に使うトークン。
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// サーバーを graceful shutdown し、スレッドの終了を待つ。
    ///
    /// # Errors
    ///
    /// サーバーが終了エラーを返した、またはスレッドが panic したとき。
    pub fn shutdown(mut self) -> Result<(), EmbeddedError> {
        self.signal_shutdown();
        let Some(thread) = self.thread.take() else {
            return Ok(());
        };
        match thread.join() {
            Ok(result) => result,
            Err(_) => Err(EmbeddedError::ThreadPanicked),
        }
    }

    fn signal_shutdown(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for EmbeddedServer {
    fn drop(&mut self) {
        self.signal_shutdown();
    }
}
