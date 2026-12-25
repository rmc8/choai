//! `choai` コマンドラインインターフェース。
//!
//! `verify`（帳簿の照合）、`mcp`（MCP stdio）、`serve`（HTTP API / 任意で SPA・MCP HTTP）、
//! `backup` / `restore` / `export`（オフラインのバックアップ・復元・エクスポート）を提供する。

use std::ffi::OsString;
use std::fmt;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use choai_api::{ApiConfig, ApiState, RouterOptions};
use choai_store::Db;

const USAGE: &str = "\
使い方:
  choai verify --db <path> [--json]
  choai mcp --db <path>
  choai serve --db <path> --token-file <path> [--bind <addr:port>] [--static-dir <path>] [--mcp-http]
  choai backup --db <path> --output <file>
  choai restore --db <path> --backup <file>
  choai export --db <path> (--json | --csv <table>) [--output <file>]
  choai --help | -h

サブコマンド:
  verify    帳簿の整合を検査する
  mcp       MCP サーバーを stdio で起動する
  serve     HTTP API（と任意で SPA / MCP HTTP）を配信する
  backup    VACUUM INTO でバックアップを作る
  restore   バックアップから DB を復元する（サーバー停止中に実行）
  export    全 DB の JSON または 1 テーブルの CSV を出力する

オプション:
  --db <path>         SQLite データベースのパス（verify/backup/restore/export は既存ファイル、serve は無ければ作成）
  --json              verify の結果を JSON で出力 / export の形式
  --output <file>     backup の出力先（新規）/ export の出力先（任意）
  --backup <file>     restore のバックアップ元
  --csv <table>       export するテーブル名
  --token-file <path> serve のトークンファイル（無ければ生成、Unix は 0600）
  --bind <addr:port>  serve の待受アドレス（既定 127.0.0.1:8787）
  --static-dir <path> serve で SPA の静的ファイルを配信するディレクトリ
  --mcp-http          serve で /mcp（Streamable HTTP）を有効にする（既定無効）
  -h, --help          このヘルプを表示する

終了コード:
  0  問題なし（mcp / serve / backup / restore / export は正常終了）
  1  検査で問題を検出
  2  引数不正・ファイル不在・実行エラー
";

#[derive(Debug)]
struct CliError {
    message: String,
    show_usage: bool,
}

impl CliError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            show_usage: false,
        }
    }

    fn usage(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            show_usage: true,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

struct VerifyArgs {
    db: PathBuf,
    json: bool,
}

struct McpArgs {
    db: PathBuf,
}

struct ServeArgs {
    db: PathBuf,
    token_file: PathBuf,
    bind: SocketAddr,
    static_dir: Option<PathBuf>,
    mcp_http: bool,
}

struct BackupArgs {
    db: PathBuf,
    output: PathBuf,
}

struct RestoreArgs {
    db: PathBuf,
    backup: PathBuf,
}

enum ExportFormat {
    Json,
    Csv(String),
}

struct ExportArgs {
    db: PathBuf,
    format: ExportFormat,
    output: Option<PathBuf>,
}

fn main() -> ExitCode {
    match run(std::env::args_os().skip(1)) {
        Ok(code) => code,
        Err(err) => {
            let mut stderr = io::stderr().lock();
            let _ = writeln!(stderr, "error: {err}");
            if err.show_usage {
                let _ = write!(stderr, "{USAGE}");
            }
            ExitCode::from(2)
        }
    }
}

fn run(args: impl Iterator<Item = OsString>) -> Result<ExitCode, CliError> {
    let args: Vec<OsString> = args.collect();
    let Some(command) = args.first() else {
        return Err(CliError::usage("サブコマンドを指定してください"));
    };
    if command == "--help" || command == "-h" {
        write_stdout(USAGE)?;
        return Ok(ExitCode::SUCCESS);
    }
    match command.to_string_lossy().as_ref() {
        "verify" => {
            let parsed = parse_verify_args(&args[1..])?;
            match verify(&parsed) {
                Ok(found_issues) => Ok(ExitCode::from(u8::from(found_issues))),
                Err(err) => Err(err),
            }
        }
        "mcp" => {
            let parsed = parse_mcp_args(&args[1..])?;
            run_mcp(&parsed)
        }
        "serve" => {
            let parsed = parse_serve_args(&args[1..])?;
            run_serve(&parsed)
        }
        "backup" => {
            let parsed = parse_backup_args(&args[1..])?;
            run_backup(&parsed)
        }
        "restore" => {
            let parsed = parse_restore_args(&args[1..])?;
            run_restore(&parsed)
        }
        "export" => {
            let parsed = parse_export_args(&args[1..])?;
            run_export(&parsed)
        }
        _ => Err(CliError::usage(format!(
            "未知のサブコマンドです: {}",
            command.to_string_lossy()
        ))),
    }
}

fn flag_value<'a>(
    args: &'a [OsString],
    index: &mut usize,
    flag: &str,
) -> Result<&'a OsString, CliError> {
    let Some(value) = args.get(*index + 1) else {
        return Err(CliError::usage(format!("{flag} には値が必要です")));
    };
    *index += 2;
    Ok(value)
}

fn path_value(args: &[OsString], index: &mut usize, flag: &str) -> Result<PathBuf, CliError> {
    Ok(PathBuf::from(flag_value(args, index, flag)?))
}

fn reject_help(arg: &OsString) -> Result<(), CliError> {
    if arg == "--help" || arg == "-h" {
        return Err(CliError::usage("ヘルプは `choai --help` で表示します"));
    }
    Ok(())
}

fn parse_verify_args(args: &[OsString]) -> Result<VerifyArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        reject_help(arg)?;
        if arg == "--json" {
            json = true;
            index += 1;
            continue;
        }
        if arg == "--db" {
            db = Some(path_value(args, &mut index, "--db")?);
            continue;
        }
        return Err(CliError::usage(format!(
            "未知の引数です: {}",
            arg.to_string_lossy()
        )));
    }
    let db = db.ok_or_else(|| CliError::usage("--db <path> が必須です"))?;
    Ok(VerifyArgs { db, json })
}

fn parse_mcp_args(args: &[OsString]) -> Result<McpArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        reject_help(arg)?;
        if arg == "--db" {
            db = Some(path_value(args, &mut index, "--db")?);
            continue;
        }
        return Err(CliError::usage(format!(
            "未知の引数です: {}",
            arg.to_string_lossy()
        )));
    }
    let db = db.ok_or_else(|| CliError::usage("--db <path> が必須です"))?;
    Ok(McpArgs { db })
}

fn parse_serve_args(args: &[OsString]) -> Result<ServeArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut token_file: Option<PathBuf> = None;
    let mut static_dir: Option<PathBuf> = None;
    let mut bind = "127.0.0.1:8787".to_owned();
    let mut mcp_http = false;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        reject_help(arg)?;
        if arg == "--mcp-http" {
            mcp_http = true;
            index += 1;
            continue;
        }
        if arg == "--db" {
            db = Some(path_value(args, &mut index, "--db")?);
            continue;
        }
        if arg == "--token-file" {
            token_file = Some(path_value(args, &mut index, "--token-file")?);
            continue;
        }
        if arg == "--bind" {
            let value = flag_value(args, &mut index, "--bind")?;
            bind = value.to_string_lossy().into_owned();
            continue;
        }
        if arg == "--static-dir" {
            static_dir = Some(path_value(args, &mut index, "--static-dir")?);
            continue;
        }
        return Err(CliError::usage(format!(
            "未知の引数です: {}",
            arg.to_string_lossy()
        )));
    }
    let db = db.ok_or_else(|| CliError::usage("--db <path> が必須です"))?;
    let token_file = token_file.ok_or_else(|| CliError::usage("--token-file <path> が必須です"))?;
    let bind = bind
        .parse::<SocketAddr>()
        .map_err(|err| CliError::usage(format!("--bind のアドレスが不正です: {err}")))?;
    if let Some(dir) = &static_dir
        && !dir.is_dir()
    {
        return Err(CliError::new(format!(
            "静的ファイルのディレクトリが見つかりません: {}",
            dir.display()
        )));
    }
    Ok(ServeArgs {
        db,
        token_file,
        bind,
        static_dir,
        mcp_http,
    })
}

fn parse_backup_args(args: &[OsString]) -> Result<BackupArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        reject_help(arg)?;
        if arg == "--db" {
            db = Some(path_value(args, &mut index, "--db")?);
            continue;
        }
        if arg == "--output" {
            output = Some(path_value(args, &mut index, "--output")?);
            continue;
        }
        return Err(CliError::usage(format!(
            "未知の引数です: {}",
            arg.to_string_lossy()
        )));
    }
    let db = db.ok_or_else(|| CliError::usage("--db <path> が必須です"))?;
    let output = output.ok_or_else(|| CliError::usage("--output <file> が必須です"))?;
    Ok(BackupArgs { db, output })
}

fn parse_restore_args(args: &[OsString]) -> Result<RestoreArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut backup: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        reject_help(arg)?;
        if arg == "--db" {
            db = Some(path_value(args, &mut index, "--db")?);
            continue;
        }
        if arg == "--backup" {
            backup = Some(path_value(args, &mut index, "--backup")?);
            continue;
        }
        return Err(CliError::usage(format!(
            "未知の引数です: {}",
            arg.to_string_lossy()
        )));
    }
    let db = db.ok_or_else(|| CliError::usage("--db <path> が必須です"))?;
    let backup = backup.ok_or_else(|| CliError::usage("--backup <file> が必須です"))?;
    Ok(RestoreArgs { db, backup })
}

fn parse_export_args(args: &[OsString]) -> Result<ExportArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut json = false;
    let mut csv: Option<String> = None;
    let mut output: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        reject_help(arg)?;
        if arg == "--json" {
            json = true;
            index += 1;
            continue;
        }
        if arg == "--csv" {
            let value = flag_value(args, &mut index, "--csv")?;
            csv = Some(value.to_string_lossy().into_owned());
            continue;
        }
        if arg == "--db" {
            db = Some(path_value(args, &mut index, "--db")?);
            continue;
        }
        if arg == "--output" {
            output = Some(path_value(args, &mut index, "--output")?);
            continue;
        }
        return Err(CliError::usage(format!(
            "未知の引数です: {}",
            arg.to_string_lossy()
        )));
    }
    let db = db.ok_or_else(|| CliError::usage("--db <path> が必須です"))?;
    let format = match (json, csv) {
        (true, None) => ExportFormat::Json,
        (false, Some(table)) => ExportFormat::Csv(table),
        (true, Some(_)) => {
            return Err(CliError::usage("--json と --csv は同時に指定できません"));
        }
        (false, None) => {
            return Err(CliError::usage("--json または --csv <table> が必須です"));
        }
    };
    Ok(ExportArgs { db, format, output })
}

fn require_db_file(path: &Path) -> Result<(), CliError> {
    if path.is_file() {
        Ok(())
    } else {
        Err(CliError::new(format!(
            "データベースファイルが見つかりません: {}",
            path.display()
        )))
    }
}

fn open_db(path: &Path) -> Result<Db, CliError> {
    Db::open(path).map_err(|err| {
        CliError::new(format!(
            "データベースを開けません ({}): {err}",
            path.display()
        ))
    })
}

fn run_mcp(args: &McpArgs) -> Result<ExitCode, CliError> {
    require_db_file(&args.db)?;
    let db = open_db(&args.db)?;
    choai_mcp::run_stdio(db)
        .map_err(|err| CliError::new(format!("MCP サーバーを実行できません: {err}")))?;
    Ok(ExitCode::SUCCESS)
}

fn generate_token() -> Result<String, CliError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|err| CliError::new(format!("乱数を取得できません: {err}")))?;
    let mut token = String::with_capacity(64);
    for byte in bytes {
        let _ = write!(token, "{byte:02x}");
    }
    Ok(token)
}

#[cfg(unix)]
fn write_new_token_file(path: &Path, token: &str) -> Result<(), CliError> {
    use std::os::unix::fs::OpenOptionsExt as _;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|err| {
            CliError::new(format!(
                "トークンファイルを作成できません ({}): {err}",
                path.display()
            ))
        })?;
    file.write_all(token.as_bytes())
        .and_then(|()| file.write_all(b"\n"))
        .map_err(|err| CliError::new(format!("トークンを書き込めません: {err}")))
}

#[cfg(not(unix))]
fn write_new_token_file(path: &Path, token: &str) -> Result<(), CliError> {
    std::fs::write(path, format!("{token}\n")).map_err(|err| {
        CliError::new(format!(
            "トークンファイルを作成できません ({}): {err}",
            path.display()
        ))
    })
}

fn load_or_create_token(path: &Path) -> Result<String, CliError> {
    if path.exists() {
        let raw = std::fs::read_to_string(path).map_err(|err| {
            CliError::new(format!(
                "トークンファイルを読めません ({}): {err}",
                path.display()
            ))
        })?;
        let token = raw.trim().to_owned();
        if token.is_empty() {
            return Err(CliError::new(format!(
                "トークンファイルが空です: {}",
                path.display()
            )));
        }
        return Ok(token);
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
        && !parent.is_dir()
    {
        return Err(CliError::new(format!(
            "トークンファイルのディレクトリがありません: {}",
            parent.display()
        )));
    }
    let token = generate_token()?;
    write_new_token_file(path, &token)?;
    let mut stderr = io::stderr().lock();
    let _ = writeln!(stderr, "トークンを生成しました: {}", path.display());
    Ok(token)
}

fn run_serve(args: &ServeArgs) -> Result<ExitCode, CliError> {
    let token = load_or_create_token(&args.token_file)?;
    let config =
        ApiConfig::new(token).map_err(|err| CliError::new(format!("トークンが不正です: {err}")))?;
    let db = open_db(&args.db)?;
    let state = ApiState::new(Arc::new(db), config);
    let options = RouterOptions {
        static_dir: args.static_dir.clone(),
        mcp_http: args.mcp_http,
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|err| CliError::new(format!("ランタイムを作成できません: {err}")))?;
    runtime.block_on(serve_async(args.bind, state, options))
}

async fn serve_async(
    bind: SocketAddr,
    state: ApiState,
    options: RouterOptions,
) -> Result<ExitCode, CliError> {
    let listener = tokio::net::TcpListener::bind(bind)
        .await
        .map_err(|err| CliError::new(format!("待受できません ({bind}): {err}")))?;
    let local = listener
        .local_addr()
        .map_err(|err| CliError::new(format!("待受アドレスを取得できません: {err}")))?;
    {
        let mut stderr = io::stderr().lock();
        let _ = writeln!(stderr, "listening on http://{local}");
    }
    choai_api::serve_with_options(listener, state, options)
        .await
        .map_err(|err| CliError::new(format!("サーバーを実行できません: {err}")))?;
    Ok(ExitCode::SUCCESS)
}

fn run_backup(args: &BackupArgs) -> Result<ExitCode, CliError> {
    require_db_file(&args.db)?;
    let db = open_db(&args.db)?;
    db.backup_to(&args.output).map_err(|err| {
        CliError::new(format!(
            "バックアップを作成できません ({}): {err}",
            args.output.display()
        ))
    })?;
    write_stdout(&format!("{}\n", args.output.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn run_restore(args: &RestoreArgs) -> Result<ExitCode, CliError> {
    if !args.backup.is_file() {
        return Err(CliError::new(format!(
            "バックアップファイルが見つかりません: {}",
            args.backup.display()
        )));
    }
    choai_store::restore_from(&args.backup, &args.db).map_err(|err| {
        CliError::new(format!(
            "バックアップから復元できません ({}): {err}",
            args.backup.display()
        ))
    })?;
    write_stdout(&format!("{}\n", args.db.display()))?;
    Ok(ExitCode::SUCCESS)
}

fn run_export(args: &ExportArgs) -> Result<ExitCode, CliError> {
    require_db_file(&args.db)?;
    let db = open_db(&args.db)?;
    let text = match &args.format {
        ExportFormat::Json => db
            .export_json()
            .map_err(|err| CliError::new(format!("JSON をエクスポートできません: {err}")))?,
        ExportFormat::Csv(table) => db
            .export_table_csv(table)
            .map_err(|err| CliError::new(format!("CSV をエクスポートできません: {err}")))?,
    };
    if let Some(output) = &args.output {
        std::fs::write(output, text.as_bytes()).map_err(|err| {
            CliError::new(format!(
                "エクスポート先に書き込めません ({}): {err}",
                output.display()
            ))
        })?;
    } else {
        write_stdout(&text)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn verify(args: &VerifyArgs) -> Result<bool, CliError> {
    require_db_file(&args.db)?;
    let db = open_db(&args.db)?;
    let report = db
        .verify_ledger()
        .map_err(|err| CliError::new(format!("検査を実行できません: {err}")))?;
    if args.json {
        let json = serde_json::to_string(&report)
            .map_err(|err| CliError::new(format!("JSON 化に失敗しました: {err}")))?;
        write_stdout(&format!("{json}\n"))?;
    } else if report.is_ok() {
        write_stdout("OK: 帳簿の検査に問題はありません\n")?;
    } else {
        let mut output = String::new();
        for issue in &report.issues {
            let _ = writeln!(
                output,
                "[{}] {}: {}",
                issue.code.as_str(),
                issue.subject,
                issue.message
            );
        }
        write_stdout(&output)?;
    }
    Ok(!report.is_ok())
}

fn write_stdout(text: &str) -> Result<(), CliError> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
        .map_err(|err| CliError::new(format!("標準出力に書けません: {err}")))
}
