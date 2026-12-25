//! `choai` コマンドラインインターフェース。
//!
//! `choai verify`（帳簿の照合）と `choai mcp`（MCP サーバーの stdio 起動）を提供する。

use std::ffi::OsString;
use std::fmt;
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use choai_store::Db;

const USAGE: &str = "\
使い方:
  choai verify --db <path> [--json]
  choai mcp --db <path>
  choai --help | -h

サブコマンド:
  verify    帳簿の整合を検査する
  mcp       MCP サーバーを stdio で起動する

オプション:
  --db <path>  既存の SQLite データベースのパス（必須）
  --json       検査結果を JSON で出力する（verify のみ）
  -h, --help   このヘルプを表示する

終了コード:
  0  問題なし（mcp は正常終了）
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
        _ => Err(CliError::usage(format!(
            "未知のサブコマンドです: {}",
            command.to_string_lossy()
        ))),
    }
}

fn parse_verify_args(args: &[OsString]) -> Result<VerifyArgs, CliError> {
    let mut db: Option<PathBuf> = None;
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--help" || arg == "-h" {
            return Err(CliError::usage("ヘルプは `choai --help` で表示します"));
        }
        if arg == "--json" {
            json = true;
            index += 1;
            continue;
        }
        if arg == "--db" {
            let Some(value) = args.get(index + 1) else {
                return Err(CliError::usage("--db にはパスが必要です"));
            };
            db = Some(PathBuf::from(value));
            index += 2;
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
        if arg == "--help" || arg == "-h" {
            return Err(CliError::usage("ヘルプは `choai --help` で表示します"));
        }
        if arg == "--db" {
            let Some(value) = args.get(index + 1) else {
                return Err(CliError::usage("--db にはパスが必要です"));
            };
            db = Some(PathBuf::from(value));
            index += 2;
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

fn run_mcp(args: &McpArgs) -> Result<ExitCode, CliError> {
    if !args.db.is_file() {
        return Err(CliError::new(format!(
            "データベースファイルが見つかりません: {}",
            args.db.display()
        )));
    }
    let db = Db::open(&args.db).map_err(|err| {
        CliError::new(format!(
            "データベースを開けません ({}): {err}",
            args.db.display()
        ))
    })?;
    choai_mcp::run_stdio(db)
        .map_err(|err| CliError::new(format!("MCP サーバーを実行できません: {err}")))?;
    Ok(ExitCode::SUCCESS)
}

fn verify(args: &VerifyArgs) -> Result<bool, CliError> {
    if !args.db.is_file() {
        return Err(CliError::new(format!(
            "データベースファイルが見つかりません: {}",
            args.db.display()
        )));
    }
    let db = Db::open(&args.db).map_err(|err| {
        CliError::new(format!(
            "データベースを開けません ({}): {err}",
            args.db.display()
        ))
    })?;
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
