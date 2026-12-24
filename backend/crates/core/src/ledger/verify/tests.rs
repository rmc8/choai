use super::*;
use crate::ledger::{
    AccountCategory, FiscalYearStatus, JournalLine, TaxCategory, compute_content_hash,
};
use crate::{IsoDate, TaxYear, Yen};

fn accounts() -> Vec<Account> {
    vec![
        Account::new("1001", "現金", AccountCategory::Asset).unwrap(),
        Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
    ]
}

fn fiscal_years() -> Vec<FiscalYear> {
    vec![FiscalYear::new(
        TaxYear::new(2025).unwrap(),
        FiscalYearStatus::Open,
    )]
}

fn valid_journal(id: i64, amount: i64) -> Journal {
    let lines = vec![
        JournalLine {
            side: Side::Debit,
            account_code: "1001".to_owned(),
            amount: Yen::new(amount),
            tax_category: TaxCategory::OutOfScope,
        },
        JournalLine {
            side: Side::Credit,
            account_code: "4001".to_owned(),
            amount: Yen::new(amount),
            tax_category: TaxCategory::TaxableSale10,
        },
    ];
    let date = IsoDate::new("2025-03-01").unwrap();
    let new = NewJournal {
        date: date.clone(),
        description: "売上".to_owned(),
        counterparty: None,
        source: "test".to_owned(),
        lines: lines.clone(),
    };
    Journal {
        id,
        fiscal_year: TaxYear::new(2025).unwrap(),
        date,
        description: "売上".to_owned(),
        counterparty: None,
        source: "test".to_owned(),
        content_hash: compute_content_hash(&new),
        lines,
    }
}

#[test]
fn valid_data_has_no_issues() {
    let issues = verify_records(
        &accounts(),
        &fiscal_years(),
        &[],
        &[valid_journal(1, 50_000)],
    );
    assert!(issues.is_empty(), "{issues:?}");
}

#[test]
fn detects_line_and_balance_issues() {
    let mut bad = valid_journal(1, 50_000);
    bad.lines[0].amount = Yen::new(40_000);
    let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
    let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&VerifyCode::JournalUnbalanced));
    assert!(codes.contains(&VerifyCode::JournalHashMismatch));
    assert!(codes.contains(&VerifyCode::TrialBalanceUnbalanced));

    let mut few = valid_journal(1, 50_000);
    few.lines.truncate(1);
    let issues = verify_records(&accounts(), &fiscal_years(), &[], &[few]);
    assert!(
        issues
            .iter()
            .any(|i| i.code == VerifyCode::JournalInsufficientLines)
    );
}

#[test]
fn detects_non_positive_and_unknown_account() {
    let mut bad = valid_journal(1, 50_000);
    bad.lines[0].amount = Yen::ZERO;
    bad.lines[0].account_code = "9999".to_owned();
    let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
    let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&VerifyCode::JournalNonPositiveAmount));
    assert!(codes.contains(&VerifyCode::JournalUnknownAccount));
}

#[test]
fn detects_fiscal_year_and_field_issues() {
    let mut bad = valid_journal(1, 50_000);
    bad.fiscal_year = TaxYear::new(2026).unwrap();
    bad.description = "  ".to_owned();
    let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
    let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&VerifyCode::JournalFiscalYearMismatch));
    assert!(codes.contains(&VerifyCode::JournalFiscalYearMissing));
    assert!(codes.contains(&VerifyCode::JournalInvalidField));
}

#[test]
fn detects_duplicate_hash() {
    let a = valid_journal(1, 50_000);
    let b = valid_journal(2, 50_000);
    let issues = verify_records(&accounts(), &fiscal_years(), &[], &[a, b]);
    assert!(
        issues
            .iter()
            .any(|i| i.code == VerifyCode::DuplicateContentHash)
    );
}

#[test]
fn reports_uncomputable_trial_balance_and_balance_sheet() {
    let mut bad = valid_journal(1, 50_000);
    bad.lines[0].account_code = "9999".to_owned();
    let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
    let report_issues: Vec<&VerifyIssue> = issues
        .iter()
        .filter(|issue| issue.code == VerifyCode::ReportCalculationFailed)
        .collect();
    assert_eq!(report_issues.len(), 2, "{issues:?}");
    assert!(
        report_issues
            .iter()
            .all(|issue| issue.subject == "fiscal_year:2025")
    );
    assert!(
        report_issues
            .iter()
            .any(|issue| issue.message.contains("残高試算表"))
    );
    assert!(
        report_issues
            .iter()
            .any(|issue| issue.message.contains("貸借対照表"))
    );
}

#[test]
fn detects_opening_issues() {
    let openings = [
        OpeningBalance {
            fiscal_year: TaxYear::new(2025).unwrap(),
            account_code: "1001".to_owned(),
            side: Side::Debit,
            amount: Yen::new(100),
        },
        OpeningBalance {
            fiscal_year: TaxYear::new(2025).unwrap(),
            account_code: "9999".to_owned(),
            side: Side::Credit,
            amount: Yen::ZERO,
        },
    ];
    let issues = verify_records(&accounts(), &fiscal_years(), &openings, &[]);
    let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
    assert!(codes.contains(&VerifyCode::OpeningUnknownAccount));
    assert!(codes.contains(&VerifyCode::OpeningNonPositiveAmount));
    assert!(codes.contains(&VerifyCode::OpeningUnbalanced));

    let mut other_year = openings[0].clone();
    other_year.fiscal_year = TaxYear::new(2024).unwrap();
    let issues = verify_records(&accounts(), &fiscal_years(), &[other_year], &[]);
    assert!(
        issues
            .iter()
            .any(|i| i.code == VerifyCode::OpeningFiscalYearMissing)
    );
}
