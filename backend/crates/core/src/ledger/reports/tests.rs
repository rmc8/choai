use super::*;
use crate::IsoDate;
use crate::ledger::{JournalLine, Side, TaxCategory};

fn account(code: &str, name: &str, category: AccountCategory) -> Account {
    Account::new(code, name, category).unwrap()
}

fn accounts() -> Vec<Account> {
    vec![
        account("1001", "現金", AccountCategory::Asset),
        account("2001", "買掛金", AccountCategory::Liability),
        account("3001", "元入金", AccountCategory::Equity),
        account("4001", "売上", AccountCategory::Revenue),
        account("5001", "仕入", AccountCategory::Expense),
    ]
}

fn opening(year: i32, code: &str, side: Side, amount: i64) -> OpeningBalance {
    OpeningBalance {
        fiscal_year: crate::TaxYear::new(year).unwrap(),
        account_code: code.to_owned(),
        side,
        amount: Yen::new(amount),
    }
}

fn line(side: Side, code: &str, amount: i64) -> JournalLine {
    JournalLine {
        side,
        account_code: code.to_owned(),
        amount: Yen::new(amount),
        tax_category: TaxCategory::OutOfScope,
    }
}

fn journal(id: i64, date: &str, lines: Vec<JournalLine>) -> Journal {
    Journal {
        id,
        fiscal_year: crate::TaxYear::new(2025).unwrap(),
        date: IsoDate::new(date).unwrap(),
        description: format!("仕訳{id}"),
        counterparty: None,
        source: "test".to_owned(),
        content_hash: format!("{id:064}"),
        lines,
    }
}

#[test]
fn trial_balance_with_opening_and_journals() {
    let openings = [
        opening(2025, "1001", Side::Debit, 100_000),
        opening(2025, "3001", Side::Credit, 100_000),
    ];
    let journals = [
        journal(
            1,
            "2025-03-01",
            vec![
                line(Side::Debit, "5001", 30_000),
                line(Side::Credit, "2001", 30_000),
            ],
        ),
        journal(
            2,
            "2025-04-01",
            vec![
                line(Side::Debit, "1001", 50_000),
                line(Side::Credit, "4001", 50_000),
            ],
        ),
    ];
    let tb = trial_balance(&accounts(), &openings, &journals).unwrap();
    assert!(tb.is_balanced());
    assert_eq!(tb.total_debit, Yen::new(180_000));
    assert_eq!(tb.total_credit, Yen::new(180_000));
    let cash = tb.rows.iter().find(|r| r.account.code == "1001").unwrap();
    assert_eq!(cash.opening_debit, Yen::new(100_000));
    assert_eq!(cash.period_debit, Yen::new(50_000));
    assert_eq!(cash.closing_debit, Yen::new(150_000));
    assert_eq!(cash.closing_credit, Yen::ZERO);
}

#[test]
fn profit_and_loss_computes_net_income() {
    let journals = [
        journal(
            1,
            "2025-03-01",
            vec![
                line(Side::Debit, "5001", 30_000),
                line(Side::Credit, "2001", 30_000),
            ],
        ),
        journal(
            2,
            "2025-04-01",
            vec![
                line(Side::Debit, "1001", 50_000),
                line(Side::Credit, "4001", 50_000),
            ],
        ),
    ];
    let pl = profit_and_loss(&accounts(), &[], &journals).unwrap();
    assert_eq!(pl.total_revenue, Yen::new(50_000));
    assert_eq!(pl.total_expense, Yen::new(30_000));
    assert_eq!(pl.net_income, Yen::new(20_000));
    assert_eq!(pl.revenues.len(), 1);
    assert_eq!(pl.expenses.len(), 1);
}

#[test]
fn profit_and_loss_handles_loss() {
    let journals = [journal(
        1,
        "2025-03-01",
        vec![
            line(Side::Debit, "5001", 80_000),
            line(Side::Credit, "2001", 80_000),
        ],
    )];
    let pl = profit_and_loss(&accounts(), &[], &journals).unwrap();
    assert_eq!(pl.net_income, Yen::new(-80_000));
}

#[test]
fn balance_sheet_satisfies_identity() {
    let openings = [
        opening(2025, "1001", Side::Debit, 100_000),
        opening(2025, "3001", Side::Credit, 100_000),
    ];
    let journals = [
        journal(
            1,
            "2025-03-01",
            vec![
                line(Side::Debit, "5001", 30_000),
                line(Side::Credit, "2001", 30_000),
            ],
        ),
        journal(
            2,
            "2025-04-01",
            vec![
                line(Side::Debit, "1001", 50_000),
                line(Side::Credit, "4001", 50_000),
            ],
        ),
    ];
    let bs = balance_sheet(&accounts(), &openings, &journals).unwrap();
    assert_eq!(bs.total_assets, Yen::new(150_000));
    assert_eq!(bs.total_liabilities, Yen::new(30_000));
    assert_eq!(bs.total_equity, Yen::new(100_000));
    assert_eq!(bs.net_income, Yen::new(20_000));
    assert_eq!(bs.total_assets, bs.total_liabilities_and_equity);
}

#[test]
fn general_ledger_running_balance() {
    let cash = account("1001", "現金", AccountCategory::Asset);
    let opening = opening(2025, "1001", Side::Debit, 100_000);
    let journals = [
        journal(
            1,
            "2025-03-01",
            vec![
                line(Side::Credit, "1001", 20_000),
                line(Side::Debit, "5001", 20_000),
            ],
        ),
        journal(
            2,
            "2025-04-01",
            vec![
                line(Side::Debit, "1001", 50_000),
                line(Side::Credit, "4001", 50_000),
            ],
        ),
    ];
    let gl = general_ledger(&cash, Some(&opening), &journals).unwrap();
    assert_eq!(gl.entries.len(), 2);
    assert_eq!(gl.entries[0].journal_id, 1);
    assert_eq!(gl.entries[0].running_balance, Yen::new(80_000));
    assert_eq!(gl.entries[1].journal_id, 2);
    assert_eq!(gl.entries[1].running_balance, Yen::new(130_000));
    assert_eq!(gl.closing_balance, Yen::new(130_000));
}

#[test]
fn general_ledger_without_opening_can_go_negative() {
    let cash = account("1001", "現金", AccountCategory::Asset);
    let journals = [journal(
        1,
        "2025-03-01",
        vec![
            line(Side::Credit, "1001", 20_000),
            line(Side::Debit, "5001", 20_000),
        ],
    )];
    let gl = general_ledger(&cash, None, &journals).unwrap();
    assert_eq!(gl.closing_balance, Yen::new(-20_000));
    assert!(gl.opening.is_none());
}

#[test]
fn journal_book_sorts_and_totals() {
    let journals = [
        journal(
            2,
            "2025-04-01",
            vec![
                line(Side::Debit, "1001", 50_000),
                line(Side::Credit, "4001", 50_000),
            ],
        ),
        journal(
            1,
            "2025-03-01",
            vec![
                line(Side::Debit, "5001", 30_000),
                line(Side::Credit, "2001", 30_000),
            ],
        ),
    ];
    let book = journal_book(&journals).unwrap();
    assert_eq!(book.journals.len(), 2);
    assert_eq!(book.journals[0].id, 1);
    assert_eq!(book.total_debit, Yen::new(80_000));
    assert_eq!(book.total_credit, Yen::new(80_000));
}
