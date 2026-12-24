use rusqlite::Connection;

use choai_core::{
    Account, BalanceSheet, GeneralLedger, Journal, JournalBook, OpeningBalance, ProfitAndLoss,
    TaxYear, TrialBalance,
};

use crate::error::StoreError;
use crate::ledger::fiscal_years;

struct ReportInputs {
    accounts: Vec<Account>,
    openings: Vec<OpeningBalance>,
    journals: Vec<Journal>,
}

fn load_inputs(conn: &Connection, year: TaxYear) -> Result<ReportInputs, StoreError> {
    fiscal_years::ensure_exists(conn, year)?;
    let accounts = crate::ledger::list_accounts(conn)?;
    let openings = crate::ledger::opening::list_year(conn, year.year())?;
    let journals = crate::ledger::list_journals(conn, year)?;
    Ok(ReportInputs {
        accounts,
        openings,
        journals,
    })
}

/// 仕訳帳（日付昇順・ID 昇順、貸借合計つき）を返す。
///
/// # Errors
///
/// 会計年度が無い場合は [`StoreError::FiscalYearNotFound`]、保存値が不正な場合は
/// [`StoreError::InvalidData`]。
pub fn journal_book(conn: &Connection, year: TaxYear) -> Result<JournalBook, StoreError> {
    fiscal_years::ensure_exists(conn, year)?;
    let journals = crate::ledger::list_journals(conn, year)?;
    Ok(choai_core::journal_book(&journals)?)
}

/// 総勘定元帳（1 科目）を返す。
///
/// # Errors
///
/// 会計年度が無い場合は [`StoreError::FiscalYearNotFound`]、科目が無い場合は
/// [`StoreError::AccountNotFound`]。
pub fn general_ledger(
    conn: &Connection,
    year: TaxYear,
    account_code: &str,
) -> Result<GeneralLedger, StoreError> {
    fiscal_years::ensure_exists(conn, year)?;
    let account = crate::ledger::get_account(conn, account_code)?
        .ok_or_else(|| StoreError::AccountNotFound(account_code.to_owned()))?;
    let openings = crate::ledger::opening::list_year(conn, year.year())?;
    let opening = openings
        .into_iter()
        .find(|balance| balance.account_code == account.code);
    let journals = crate::ledger::list_journals(conn, year)?;
    Ok(choai_core::general_ledger(
        &account,
        opening.as_ref(),
        &journals,
    )?)
}

/// 残高試算表を返す。
///
/// # Errors
///
/// 会計年度が無い場合は [`StoreError::FiscalYearNotFound`]、保存値が不正な場合は
/// [`StoreError::InvalidData`] / [`StoreError::Ledger`]。
pub fn trial_balance(conn: &Connection, year: TaxYear) -> Result<TrialBalance, StoreError> {
    let inputs = load_inputs(conn, year)?;
    Ok(choai_core::trial_balance(
        &inputs.accounts,
        &inputs.openings,
        &inputs.journals,
    )?)
}

/// 損益計算書を返す。
///
/// # Errors
///
/// 会計年度が無い場合は [`StoreError::FiscalYearNotFound`]、保存値が不正な場合は
/// [`StoreError::InvalidData`] / [`StoreError::Ledger`]。
pub fn profit_and_loss(conn: &Connection, year: TaxYear) -> Result<ProfitAndLoss, StoreError> {
    let inputs = load_inputs(conn, year)?;
    Ok(choai_core::profit_and_loss(
        &inputs.accounts,
        &inputs.openings,
        &inputs.journals,
    )?)
}

/// 貸借対照表を返す。
///
/// # Errors
///
/// 会計年度が無い場合は [`StoreError::FiscalYearNotFound`]、保存値が不正な場合は
/// [`StoreError::InvalidData`] / [`StoreError::Ledger`]。
pub fn balance_sheet(conn: &Connection, year: TaxYear) -> Result<BalanceSheet, StoreError> {
    let inputs = load_inputs(conn, year)?;
    Ok(choai_core::balance_sheet(
        &inputs.accounts,
        &inputs.openings,
        &inputs.journals,
    )?)
}
