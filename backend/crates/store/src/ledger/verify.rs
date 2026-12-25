use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use choai_core::ledger::assets::{DepreciationPost, FixedAsset, verify_asset_records};
use choai_core::securities::{
    FxConversion, RsuVest, SecuritiesIncome, SecuritiesTransaction, verify_securities_records,
};
use choai_core::{Side, TaxCategory, VerificationReport, VerifyCode, VerifyIssue, verify_records};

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
    let assets = crate::ledger::list_fixed_assets(conn)?;
    let posts = crate::ledger::assets::list_all_depreciation_posts(conn)?;
    let securities_accounts = crate::securities::list_accounts(conn)?;
    let securities_instruments = crate::securities::list_instruments(conn)?;
    let securities_transactions = crate::securities::list_transactions(conn)?;
    let securities_income = crate::securities::list_income(conn)?;
    let rsu_vests = crate::securities::list_rsu_vests(conn)?;
    let mut issues = verify_records(&accounts, &fiscal_years, &openings, &journals);
    issues.extend(verify_asset_records(
        &accounts,
        &fiscal_years,
        &assets,
        &posts,
    ));
    issues.extend(verify_securities_records(
        &securities_accounts,
        &securities_instruments,
        &securities_transactions,
        &securities_income,
        &rsu_vests,
    ));
    check_securities_fx(
        conn,
        &securities_transactions,
        &securities_income,
        &rsu_vests,
        &mut issues,
    )?;
    check_orphan_lines(conn, &mut issues)?;
    check_securities_carryovers(conn, &mut issues)?;
    check_foreign_tax_carryovers(conn, &mut issues)?;
    check_asset_orphans(conn, &mut issues)?;
    check_depreciation_journals(conn, &assets, &posts, &mut issues)?;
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

fn check_securities_carryovers(
    conn: &Connection,
    issues: &mut Vec<VerifyIssue>,
) -> Result<(), StoreError> {
    let mut stmt =
        conn.prepare("SELECT tax_year, amount FROM securities_loss_carryovers ORDER BY tax_year")?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    let latest_year = entries
        .iter()
        .filter(|(year, amount)| (1..=9999).contains(year) && *amount > 0)
        .map(|(year, _)| *year)
        .max();
    for (year, amount) in entries {
        let subject = format!("securities_carryover:{year}");
        if !(1..=9999).contains(&year) || amount <= 0 {
            push(
                issues,
                VerifyCode::SecuritiesCarryoverInvalid,
                subject,
                format!("繰越損失の残高が不正です: year={year}, amount={amount}"),
            );
            continue;
        }
        if let Some(latest) = latest_year
            && year < latest - 3
        {
            push(
                issues,
                VerifyCode::SecuritiesCarryoverExpired,
                subject,
                format!("3 年を超えた繰越損失の残高が残っています: year={year}, latest={latest}"),
            );
        }
    }
    Ok(())
}

fn check_foreign_tax_carryovers(
    conn: &Connection,
    issues: &mut Vec<VerifyIssue>,
) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT tax_year, excess, income_margin, prefectural_margin, municipal_margin
         FROM foreign_tax_carryovers ORDER BY tax_year",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, i64>(4)?,
        ))
    })?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    let latest_year = entries
        .iter()
        .filter(|(year, excess, income, pref, muni)| {
            (1..=9999).contains(year)
                && *excess >= 0
                && *income >= 0
                && *pref >= 0
                && *muni >= 0
                && (*excess > 0 || *income > 0 || *pref > 0 || *muni > 0)
        })
        .map(|(year, ..)| *year)
        .max();
    for (year, excess, income, pref, muni) in entries {
        let subject = format!("foreign_tax_carryover:{year}");
        if !(1..=9999).contains(&year)
            || excess < 0
            || income < 0
            || pref < 0
            || muni < 0
            || (excess == 0 && income == 0 && pref == 0 && muni == 0)
        {
            push(
                issues,
                VerifyCode::ForeignTaxCarryoverInvalid,
                subject,
                format!(
                    "外国税額控除の繰越残高が不正です: year={year}, excess={excess}, income={income}, prefectural={pref}, municipal={muni}"
                ),
            );
            continue;
        }
        if let Some(latest) = latest_year
            && year < latest - 3
        {
            push(
                issues,
                VerifyCode::ForeignTaxCarryoverExpired,
                subject,
                format!(
                    "3 年を超えた外国税額控除の繰越残高が残っています: year={year}, latest={latest}"
                ),
            );
        }
    }
    Ok(())
}

fn check_asset_orphans(conn: &Connection, issues: &mut Vec<VerifyIssue>) -> Result<(), StoreError> {
    let mut stmt = conn.prepare(
        "SELECT e.asset_id, e.fiscal_year
         FROM depreciation_entries e LEFT JOIN fixed_assets a ON a.id = e.asset_id
         WHERE a.id IS NULL ORDER BY e.asset_id, e.fiscal_year",
    )?;
    let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    for row in rows {
        let (asset_id, fiscal_year) = row?;
        push(
            issues,
            VerifyCode::DepreciationOrphan,
            format!("asset:{asset_id}:{fiscal_year}"),
            format!(
                "資産が存在しない償却エントリがあります: asset_id={asset_id}, fiscal_year={fiscal_year}"
            ),
        );
    }
    Ok(())
}

fn check_depreciation_journals(
    conn: &Connection,
    assets: &[FixedAsset],
    posts: &[DepreciationPost],
    issues: &mut Vec<VerifyIssue>,
) -> Result<(), StoreError> {
    for post in posts {
        let Some(journal_id) = post.journal_id else {
            continue;
        };
        let entry = &post.entry;
        let subject = format!("asset:{}:{}", entry.asset_id, entry.fiscal_year.year());
        let journal = crate::ledger::get_journal(conn, journal_id)?;
        let Some(journal) = journal else {
            push(
                issues,
                VerifyCode::DepreciationJournalMissing,
                subject,
                format!("償却費の仕訳が存在しません: journal_id={journal_id}"),
            );
            continue;
        };
        let Some(asset) = assets.iter().find(|asset| asset.id == entry.asset_id) else {
            continue;
        };
        let credit_code = asset
            .accumulated_depreciation_account_code
            .as_deref()
            .unwrap_or(asset.asset_account_code.as_str());
        let mut debit_ok = false;
        let mut credit_ok = false;
        for line in &journal.lines {
            if line.amount != entry.depreciation || line.tax_category != TaxCategory::OutOfScope {
                continue;
            }
            match line.side {
                Side::Debit if line.account_code == asset.depreciation_expense_account_code => {
                    debit_ok = true;
                }
                Side::Credit if line.account_code == credit_code => {
                    credit_ok = true;
                }
                _ => {}
            }
        }
        let matches = journal.fiscal_year == entry.fiscal_year
            && journal.source == "fixed_asset"
            && journal.lines.len() == 2
            && debit_ok
            && credit_ok;
        if !matches {
            push(
                issues,
                VerifyCode::DepreciationMismatch,
                subject,
                format!("償却費の仕訳が記帳内容と一致しません: journal_id={journal_id}"),
            );
        }
    }
    Ok(())
}

fn check_securities_fx(
    conn: &Connection,
    transactions: &[SecuritiesTransaction],
    income: &[SecuritiesIncome],
    rsu_vests: &[RsuVest],
    issues: &mut Vec<VerifyIssue>,
) -> Result<(), StoreError> {
    for tx in transactions {
        if let Some(fx) = tx.fx.as_ref() {
            check_fx_conversion(
                conn,
                &format!("securities_transaction:{}", tx.id),
                fx,
                issues,
            )?;
        }
    }
    for item in income {
        if let Some(fx) = item.fx.as_ref() {
            check_fx_conversion(conn, &format!("securities_income:{}", item.id), fx, issues)?;
        }
    }
    for vest in rsu_vests {
        let subject = format!("rsu_vest:{}", vest.id);
        if let Some(fx) = vest.fx.as_ref() {
            check_fx_conversion(conn, &subject, fx, issues)?;
        }
        if let Some(fx) = vest.cost_fx.as_ref() {
            check_fx_conversion(conn, &subject, fx, issues)?;
        }
    }
    Ok(())
}

fn check_fx_conversion(
    conn: &Connection,
    subject: &str,
    fx: &FxConversion,
    issues: &mut Vec<VerifyIssue>,
) -> Result<(), StoreError> {
    let row = conn
        .query_row(
            "SELECT numerator, denominator FROM fx_rates
             WHERE rate_date = ?1 AND base = 'USD' AND quote = 'JPY' AND kind = ?2 AND source = ?3",
            params![fx.rate_date.as_str(), fx.kind.as_str(), fx.source],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    match row {
        None => push(
            issues,
            VerifyCode::SecuritiesRateMissing,
            subject.to_owned(),
            format!(
                "為替レートが fx_rates に存在しません: rate_date={}, kind={}, source={}",
                fx.rate_date,
                fx.kind.as_str(),
                fx.source,
            ),
        ),
        Some((numerator, denominator))
            if numerator != fx.numerator || denominator != fx.denominator =>
        {
            push(
                issues,
                VerifyCode::SecuritiesRateMismatch,
                subject.to_owned(),
                format!(
                    "為替レートが fx_rates と一致しません: 記録={}/{} 登録={numerator}/{denominator}",
                    fx.numerator, fx.denominator,
                ),
            );
        }
        Some(_) => {}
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
