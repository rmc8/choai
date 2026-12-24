use std::collections::HashSet;

use rusqlite::Connection;
use serde_json::Value;

use choai_core::{VerificationReport, VerifyCode, VerifyIssue, verify_records};

use crate::backup::integrity_check;
use crate::error::StoreError;

const AUDIT_TRIGGERS: [&str; 2] = [
    "trg_journal_audit_log_no_update",
    "trg_journal_audit_log_no_delete",
];

/// 全テーブルを読み、`core` の純粋検査と DB 固有の検査（孤立行・監査ログ・トリガー・
/// `SQLite` 整合性）を実行して結果を返す。
///
/// # Errors
///
/// 読み取り・`PRAGMA` 実行・保存値の変換に失敗した場合。
pub fn verify_ledger(conn: &Connection) -> Result<VerificationReport, StoreError> {
    let fiscal_years = crate::ledger::list_fiscal_years(conn)?;
    let accounts = crate::ledger::list_accounts(conn)?;
    let openings = crate::ledger::opening::list_all(conn)?;
    let journals = crate::ledger::journals::list_all_journals(conn)?;
    let mut issues = verify_records(&accounts, &fiscal_years, &openings, &journals);
    check_orphan_lines(conn, &mut issues)?;
    check_audit_log(conn, &mut issues)?;
    check_audit_triggers(conn, &mut issues)?;
    check_integrity(conn, &mut issues)?;
    Ok(VerificationReport { issues })
}

fn push(issues: &mut Vec<VerifyIssue>, code: VerifyCode, subject: String, message: String) {
    issues.push(VerifyIssue {
        code,
        subject,
        message,
    });
}

fn check_orphan_lines(conn: &Connection, issues: &mut Vec<VerifyIssue>) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT l.journal_id, l.line_no
         FROM journal_lines l LEFT JOIN journals j ON j.id = l.journal_id
         WHERE j.id IS NULL ORDER BY l.journal_id, l.line_no",
    )?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    for row in rows {
        let (journal_id, line_no) = row?;
        push(
            issues,
            VerifyCode::OrphanJournalLine,
            format!("journal_line:{journal_id}:{line_no}"),
            format!(
                "親仕訳が存在しない明細行があります: journal_id={journal_id}, line_no={line_no}"
            ),
        );
    }
    Ok(())
}

fn check_audit_log(conn: &Connection, issues: &mut Vec<VerifyIssue>) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT id, action, before_json, after_json
         FROM journal_audit_log ORDER BY id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
        ))
    })?;
    for row in rows {
        let (id, action, before_json, after_json) = row?;
        let subject = format!("audit:{id}");
        let (Ok(before), Ok(after)) = (
            serde_json::from_str::<Value>(&before_json),
            serde_json::from_str::<Value>(&after_json),
        ) else {
            push(
                issues,
                VerifyCode::AuditInvalid,
                subject,
                "監査ログの before/after が JSON として解釈できません".to_owned(),
            );
            continue;
        };
        let valid = match action.as_str() {
            "update" => before.is_object() && after.is_object(),
            "delete" => before.is_object() && after.is_null(),
            _ => false,
        };
        if !valid {
            push(
                issues,
                VerifyCode::AuditInvalid,
                subject,
                format!(
                    "監査ログの action と before/after の組み合わせが不正です: action={action}"
                ),
            );
        }
    }
    Ok(())
}

fn check_audit_triggers(
    conn: &Connection,
    issues: &mut Vec<VerifyIssue>,
) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT name FROM sqlite_master WHERE type = 'trigger'
           AND name IN ('trg_journal_audit_log_no_update', 'trg_journal_audit_log_no_delete')",
    )?;
    let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let mut existing = HashSet::new();
    for row in rows {
        existing.insert(row?);
    }
    for trigger in AUDIT_TRIGGERS {
        if !existing.contains(trigger) {
            push(
                issues,
                VerifyCode::AuditTriggerMissing,
                format!("trigger:{trigger}"),
                format!("監査ログの追記専用トリガーがありません: {trigger}"),
            );
        }
    }
    Ok(())
}

fn check_integrity(conn: &Connection, issues: &mut Vec<VerifyIssue>) -> Result<(), StoreError> {
    let report = integrity_check(conn)?;
    let integrity_ok = matches!(report.integrity.as_slice(), [only] if only == "ok");
    if !integrity_ok {
        push(
            issues,
            VerifyCode::IntegrityCheck,
            "sqlite:integrity_check".to_owned(),
            format!("integrity_check: {}", report.integrity.join("; ")),
        );
    }
    for violation in report.foreign_keys {
        let rowid = violation
            .rowid
            .map_or_else(|| "none".to_owned(), |id| id.to_string());
        push(
            issues,
            VerifyCode::ForeignKeyViolation,
            format!("sqlite:foreign_key:{}", violation.table),
            format!(
                "外部キー違反: table={}, rowid={rowid}, parent={}, fk_id={}",
                violation.table, violation.parent, violation.fk_id
            ),
        );
    }
    Ok(())
}
