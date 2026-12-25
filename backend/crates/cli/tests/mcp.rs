//! `choai mcp` の CLI 統合テスト（引数検証と stdio ハンドシェイク）。

#![allow(clippy::panic_in_result_fn, reason = "テストでは assert で失敗を表す")]

use std::io::Write;
use std::process::{Command, Output, Stdio};

use choai_store::Db;
use serde_json::{Value, json};
use tempfile::TempDir;

fn temp_db() -> Result<(TempDir, std::path::PathBuf), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let path = dir.path().join("choai.db");
    let db = Db::open(&path)?;
    drop(db);
    Ok((dir, path))
}

fn run(args: &[&str]) -> Result<Output, Box<dyn std::error::Error>> {
    let output = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args(args)
        .output()?;
    Ok(output)
}

#[test]
fn mcp_missing_db_and_bad_args_exit_two() -> Result<(), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let missing = dir.path().join("missing.db");

    let no_db = run(&["mcp"])?;
    assert_eq!(no_db.status.code(), Some(2));
    let no_db_stderr = String::from_utf8(no_db.stderr)?;
    assert!(no_db_stderr.contains("--db"), "{no_db_stderr}");

    let missing_output = run(&["mcp", "--db", missing.to_str().unwrap()])?;
    assert_eq!(missing_output.status.code(), Some(2));
    let missing_stderr = String::from_utf8(missing_output.stderr)?;
    assert!(
        missing_stderr.contains("見つかりません"),
        "{missing_stderr}"
    );
    assert!(!missing.exists());

    let unknown_flag = run(&["mcp", "--wat"])?;
    assert_eq!(unknown_flag.status.code(), Some(2));
    Ok(())
}

#[test]
fn help_mentions_mcp() -> Result<(), Box<dyn std::error::Error>> {
    let output = run(&["--help"])?;
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8(output.stdout)?;
    assert!(stdout.contains("choai mcp --db <path>"), "{stdout}");
    assert!(
        stdout.contains("MCP サーバーを stdio で起動する"),
        "{stdout}"
    );
    Ok(())
}

#[test]
fn mcp_stdio_handshake_and_tools_list() -> Result<(), Box<dyn std::error::Error>> {
    let (_dir, path) = temp_db()?;
    let mut child = Command::new(env!("CARGO_BIN_EXE_choai"))
        .args(["mcp", "--db", path.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        writeln!(
            stdin,
            "{}",
            json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": {"name": "choai-test", "version": "0.1"}
                }
            })
        )?;
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        )?;
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})
        )?;
    }
    drop(child.stdin.take());
    let output = child.wait_with_output()?;
    let stdout = String::from_utf8(output.stdout)?;
    let messages: Vec<Value> = stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(serde_json::from_str)
        .collect::<Result<_, _>>()?;
    let initialize = messages
        .iter()
        .find(|message| message["id"] == json!(1))
        .ok_or_else(|| format!("no initialize response in: {stdout}"))?;
    assert_eq!(initialize["result"]["serverInfo"]["name"], json!("choai"));
    let tools_list = messages
        .iter()
        .find(|message| message["id"] == json!(2))
        .ok_or_else(|| format!("no tools/list response in: {stdout}"))?;
    let tools = tools_list["result"]["tools"]
        .as_array()
        .ok_or_else(|| format!("no tools array in: {stdout}"))?;
    assert_eq!(tools.len(), 20);
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    for expected in [
        "get_fiscal_years",
        "verify_ledger",
        "calc_income_tax",
        "add_journal",
    ] {
        assert!(names.contains(&expected), "missing tool: {expected}");
    }
    for forbidden in ["update_journal", "delete_journal", "close_fiscal_year"] {
        assert!(!names.contains(&forbidden), "forbidden tool: {forbidden}");
    }
    assert!(
        output.status.success(),
        "mcp exited without success; stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}
