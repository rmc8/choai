use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ledger::{Account, AccountCategory, Journal, LedgerError, OpeningBalance, Side};
use crate::{IsoDate, TaxCategory, Yen};

/// 残高試算表の 1 行。`closing_debit` / `closing_credit` は期首 + 当期の残高。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalanceRow {
    /// 勘定科目。
    pub account: Account,
    /// 期首借方残高。
    pub opening_debit: Yen,
    /// 期首貸方残高。
    pub opening_credit: Yen,
    /// 当期借方合計。
    pub period_debit: Yen,
    /// 当期貸方合計。
    pub period_credit: Yen,
    /// 期末借方残高（貸方残高があるときは 0）。
    pub closing_debit: Yen,
    /// 期末貸方残高（借方残高があるときは 0）。
    pub closing_credit: Yen,
}

/// 残高試算表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrialBalance {
    /// 科目コード昇順の行（残高 0 の科目も含む）。
    pub rows: Vec<TrialBalanceRow>,
    /// 期末借方残高の合計。
    pub total_debit: Yen,
    /// 期末貸方残高の合計。
    pub total_credit: Yen,
}

impl TrialBalance {
    /// 借方合計と貸方合計が一致するか。
    #[must_use]
    pub fn is_balanced(&self) -> bool {
        self.total_debit == self.total_credit
    }
}

/// 損益計算書・貸借対照表の 1 行。符号の意味は文書化されたとおり。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountBalanceRow {
    /// 勘定科目。
    pub account: Account,
    /// 残高（収益 = 貸方 − 借方、費用 = 借方 − 貸方、資産 = 借方 − 貸方、
    /// 負債・純資産 = 貸方 − 借方）。
    pub amount: Yen,
}

/// 損益計算書。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfitAndLoss {
    /// 収益科目（残高 0 は除く、コード昇順）。
    pub revenues: Vec<AccountBalanceRow>,
    /// 費用科目（残高 0 は除く、コード昇順）。
    pub expenses: Vec<AccountBalanceRow>,
    /// 収益合計。
    pub total_revenue: Yen,
    /// 費用合計。
    pub total_expense: Yen,
    /// 当期純利益（`total_revenue - total_expense`、負なら純損失）。
    pub net_income: Yen,
}

/// 貸借対照表。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BalanceSheet {
    /// 資産科目（残高 0 は除く、コード昇順）。
    pub assets: Vec<AccountBalanceRow>,
    /// 負債科目（残高 0 は除く、コード昇順）。
    pub liabilities: Vec<AccountBalanceRow>,
    /// 純資産科目（残高 0 は除く、コード昇順）。
    pub equity: Vec<AccountBalanceRow>,
    /// 資産合計。
    pub total_assets: Yen,
    /// 負債合計。
    pub total_liabilities: Yen,
    /// 純資産合計（当期純利益を除く）。
    pub total_equity: Yen,
    /// 当期純利益。
    pub net_income: Yen,
    /// 負債 + 純資産 + 当期純利益。
    pub total_liabilities_and_equity: Yen,
}

/// 総勘定元帳の 1 行。`running_balance` は借方正の符号付き残高（期首 + 累計）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneralLedgerEntry {
    /// 仕訳 ID。
    pub journal_id: i64,
    /// 取引日。
    pub date: IsoDate,
    /// 摘要。
    pub description: String,
    /// 取引先。
    pub counterparty: Option<String>,
    /// 借方か貸方か。
    pub side: Side,
    /// 金額（正）。
    pub amount: Yen,
    /// 消費税区分。
    pub tax_category: TaxCategory,
    /// この行までの符号付き残高（借方正）。
    pub running_balance: Yen,
}

/// 総勘定元帳（1 科目）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneralLedger {
    /// 勘定科目。
    pub account: Account,
    /// 期首残高（無ければ `None`）。
    pub opening: Option<OpeningBalance>,
    /// 明細（日付昇順・仕訳 ID 昇順・明細行順）。
    pub entries: Vec<GeneralLedgerEntry>,
    /// 期末残高（借方正の符号付き残高）。
    pub closing_balance: Yen,
}

/// 仕訳帳。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalBook {
    /// 仕訳（日付昇順・ID 昇順）。
    pub journals: Vec<Journal>,
    /// 借方合計。
    pub total_debit: Yen,
    /// 貸方合計。
    pub total_credit: Yen,
}

/// 残高試算表を計算する。引数は対象年度の期首残高と仕訳（呼び出し側が年度で絞る）。
///
/// # Errors
///
/// 期首残高・仕訳の科目が `accounts` に無い、または合計が `i64` の範囲を超えた場合。
pub fn trial_balance(
    accounts: &[Account],
    opening: &[OpeningBalance],
    journals: &[Journal],
) -> Result<TrialBalance, LedgerError> {
    let mut rows: BTreeMap<String, TrialBalanceRow> = accounts
        .iter()
        .map(|account| {
            let row = TrialBalanceRow {
                account: account.clone(),
                opening_debit: Yen::ZERO,
                opening_credit: Yen::ZERO,
                period_debit: Yen::ZERO,
                period_credit: Yen::ZERO,
                closing_debit: Yen::ZERO,
                closing_credit: Yen::ZERO,
            };
            (account.code.clone(), row)
        })
        .collect();

    for balance in opening {
        let row = rows
            .get_mut(&balance.account_code)
            .ok_or_else(|| LedgerError::AccountNotFound(balance.account_code.clone()))?;
        match balance.side {
            Side::Debit => {
                row.opening_debit = add(row.opening_debit, balance.amount)?;
            }
            Side::Credit => {
                row.opening_credit = add(row.opening_credit, balance.amount)?;
            }
        }
    }

    for journal in journals {
        for line in &journal.lines {
            let row = rows
                .get_mut(&line.account_code)
                .ok_or_else(|| LedgerError::AccountNotFound(line.account_code.clone()))?;
            match line.side {
                Side::Debit => {
                    row.period_debit = add(row.period_debit, line.amount)?;
                }
                Side::Credit => {
                    row.period_credit = add(row.period_credit, line.amount)?;
                }
            }
        }
    }

    let mut total_debit = Yen::ZERO;
    let mut total_credit = Yen::ZERO;
    let mut result_rows = Vec::with_capacity(rows.len());
    for mut row in rows.into_values() {
        let opening_signed = sub(row.opening_debit, row.opening_credit)?;
        let period_signed = sub(row.period_debit, row.period_credit)?;
        let closing_signed = add(opening_signed, period_signed)?;
        if closing_signed.as_i64() >= 0 {
            row.closing_debit = closing_signed;
        } else {
            row.closing_credit = zero_minus(closing_signed)?;
        }
        total_debit = add(total_debit, row.closing_debit)?;
        total_credit = add(total_credit, row.closing_credit)?;
        result_rows.push(row);
    }
    Ok(TrialBalance {
        rows: result_rows,
        total_debit,
        total_credit,
    })
}

/// 損益計算書を計算する。
///
/// # Errors
///
/// `trial_balance` のエラー、または合計のオーバーフロー。
pub fn profit_and_loss(
    accounts: &[Account],
    opening: &[OpeningBalance],
    journals: &[Journal],
) -> Result<ProfitAndLoss, LedgerError> {
    let tb = trial_balance(accounts, opening, journals)?;
    let mut revenues = Vec::new();
    let mut expenses = Vec::new();
    let mut total_revenue = Yen::ZERO;
    let mut total_expense = Yen::ZERO;
    for row in tb.rows {
        match row.account.category {
            AccountCategory::Revenue => {
                let amount = sub(row.closing_credit, row.closing_debit)?;
                total_revenue = add(total_revenue, amount)?;
                if amount != Yen::ZERO {
                    revenues.push(AccountBalanceRow {
                        account: row.account,
                        amount,
                    });
                }
            }
            AccountCategory::Expense => {
                let amount = sub(row.closing_debit, row.closing_credit)?;
                total_expense = add(total_expense, amount)?;
                if amount != Yen::ZERO {
                    expenses.push(AccountBalanceRow {
                        account: row.account,
                        amount,
                    });
                }
            }
            _ => {}
        }
    }
    let net_income = sub(total_revenue, total_expense)?;
    Ok(ProfitAndLoss {
        revenues,
        expenses,
        total_revenue,
        total_expense,
        net_income,
    })
}

/// 貸借対照表を計算する。当期純利益を負債・純資産側に加える。
///
/// # Errors
///
/// `trial_balance` のエラー、または合計のオーバーフロー。
pub fn balance_sheet(
    accounts: &[Account],
    opening: &[OpeningBalance],
    journals: &[Journal],
) -> Result<BalanceSheet, LedgerError> {
    let tb = trial_balance(accounts, opening, journals)?;
    let mut assets = Vec::new();
    let mut liabilities = Vec::new();
    let mut equity = Vec::new();
    let mut total_assets = Yen::ZERO;
    let mut total_liabilities = Yen::ZERO;
    let mut total_equity = Yen::ZERO;
    let mut total_revenue = Yen::ZERO;
    let mut total_expense = Yen::ZERO;

    for row in tb.rows {
        match row.account.category {
            AccountCategory::Asset => {
                let amount = sub(row.closing_debit, row.closing_credit)?;
                total_assets = add(total_assets, amount)?;
                if amount != Yen::ZERO {
                    assets.push(AccountBalanceRow {
                        account: row.account,
                        amount,
                    });
                }
            }
            AccountCategory::Liability => {
                let amount = sub(row.closing_credit, row.closing_debit)?;
                total_liabilities = add(total_liabilities, amount)?;
                if amount != Yen::ZERO {
                    liabilities.push(AccountBalanceRow {
                        account: row.account,
                        amount,
                    });
                }
            }
            AccountCategory::Equity => {
                let amount = sub(row.closing_credit, row.closing_debit)?;
                total_equity = add(total_equity, amount)?;
                if amount != Yen::ZERO {
                    equity.push(AccountBalanceRow {
                        account: row.account,
                        amount,
                    });
                }
            }
            AccountCategory::Revenue => {
                let amount = sub(row.closing_credit, row.closing_debit)?;
                total_revenue = add(total_revenue, amount)?;
            }
            AccountCategory::Expense => {
                let amount = sub(row.closing_debit, row.closing_credit)?;
                total_expense = add(total_expense, amount)?;
            }
        }
    }
    let net_income = sub(total_revenue, total_expense)?;
    let total_liabilities_and_equity = add(add(total_liabilities, total_equity)?, net_income)?;
    Ok(BalanceSheet {
        assets,
        liabilities,
        equity,
        total_assets,
        total_liabilities,
        total_equity,
        net_income,
        total_liabilities_and_equity,
    })
}

/// 総勘定元帳（1 科目）を計算する。
///
/// # Errors
///
/// 期首残高の科目が一致しない、金額の符号反転・合計がオーバーフローした場合。
pub fn general_ledger(
    account: &Account,
    opening: Option<&OpeningBalance>,
    journals: &[Journal],
) -> Result<GeneralLedger, LedgerError> {
    if let Some(balance) = opening {
        if balance.account_code != account.code {
            return Err(LedgerError::AccountNotFound(balance.account_code.clone()));
        }
    }
    let mut running = match opening {
        Some(balance) => balance.signed()?,
        None => Yen::ZERO,
    };
    let mut sorted: Vec<&Journal> = journals.iter().collect();
    sorted.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)));
    let mut entries = Vec::new();
    for journal in sorted {
        for line in &journal.lines {
            if line.account_code != account.code {
                continue;
            }
            running = match line.side {
                Side::Debit => add(running, line.amount)?,
                Side::Credit => sub(running, line.amount)?,
            };
            entries.push(GeneralLedgerEntry {
                journal_id: journal.id,
                date: journal.date.clone(),
                description: journal.description.clone(),
                counterparty: journal.counterparty.clone(),
                side: line.side,
                amount: line.amount,
                tax_category: line.tax_category,
                running_balance: running,
            });
        }
    }
    Ok(GeneralLedger {
        account: account.clone(),
        opening: opening.cloned(),
        entries,
        closing_balance: running,
    })
}

/// 仕訳帳を計算する（日付昇順・ID 昇順、貸借合計つき）。
///
/// # Errors
///
/// 貸借合計のオーバーフロー。
pub fn journal_book(journals: &[Journal]) -> Result<JournalBook, LedgerError> {
    let mut sorted: Vec<&Journal> = journals.iter().collect();
    sorted.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.id.cmp(&b.id)));
    let mut total_debit = Yen::ZERO;
    let mut total_credit = Yen::ZERO;
    for journal in &sorted {
        for line in &journal.lines {
            match line.side {
                Side::Debit => total_debit = add(total_debit, line.amount)?,
                Side::Credit => total_credit = add(total_credit, line.amount)?,
            }
        }
    }
    Ok(JournalBook {
        journals: sorted.into_iter().cloned().collect(),
        total_debit,
        total_credit,
    })
}

fn add(left: Yen, right: Yen) -> Result<Yen, LedgerError> {
    left.checked_add(right).map_err(LedgerError::Kernel)
}

fn sub(left: Yen, right: Yen) -> Result<Yen, LedgerError> {
    left.checked_sub(right).map_err(LedgerError::Kernel)
}

fn zero_minus(value: Yen) -> Result<Yen, LedgerError> {
    Yen::ZERO.checked_sub(value).map_err(LedgerError::Kernel)
}

#[cfg(test)]
mod tests {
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
}
