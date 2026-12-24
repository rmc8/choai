//! 複式簿記の帳簿コア。
//!
//! 会計年度（暦年）、勘定科目、期首残高、仕訳の検証と `content_hash`、
//! 帳簿・決算書の純粋計算、帳簿整合の照合を提供する。
//! 永続化は [`crate`] ではなく `choai-store` が担う。

mod account;
mod fiscal_year;
mod journal;
mod opening;
mod reports;
mod validation;
mod verify;

use thiserror::Error;

use crate::{KernelError, Yen};

pub use account::{Account, AccountCategory};
pub use fiscal_year::{FiscalYear, FiscalYearStatus, fiscal_year_bounds, fiscal_year_of};
pub use journal::{Journal, JournalLine, NewJournal, TaxCategory, ValidatedJournal};
pub use opening::{OpeningBalance, Side, validate_opening_balances};
pub use reports::{
    AccountBalanceRow, BalanceSheet, GeneralLedger, GeneralLedgerEntry, JournalBook, ProfitAndLoss,
    TrialBalance, TrialBalanceRow, balance_sheet, general_ledger, journal_book, profit_and_loss,
    trial_balance,
};
pub use validation::{compute_content_hash, validate_journal};
pub use verify::{VerificationReport, VerifyCode, VerifyIssue, verify_records};

/// `ledger` のエラー。
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LedgerError {
    /// `kernel` のエラー。
    #[error(transparent)]
    Kernel(#[from] KernelError),
    /// 勘定科目コードが形式・区分と一致しない。
    #[error("不正な勘定科目コードです: {0}")]
    InvalidAccountCode(String),
    /// 勘定科目名が空・長すぎる。
    #[error("不正な勘定科目名です: {0}")]
    InvalidAccountName(String),
    /// 勘定科目が存在しない。
    #[error("勘定科目が見つかりません: {0}")]
    AccountNotFound(String),
    /// 勘定科目コードが重複している。
    #[error("勘定科目コードが重複しています: {0}")]
    DuplicateAccountCode(String),
    /// 摘要が空または長すぎる。
    #[error("摘要が不正です")]
    InvalidDescription,
    /// 取引先が空または長すぎる。
    #[error("取引先が不正です")]
    InvalidCounterparty,
    /// 出所が空または長すぎる。
    #[error("出所が不正です")]
    InvalidSource,
    /// 仕訳の明細が 2 行未満。
    #[error("仕訳の明細は 2 行以上必要です: {0} 行")]
    TooFewLines(usize),
    /// 金額が正でない。
    #[error("金額は正の値である必要があります")]
    NonPositiveAmount(Yen),
    /// 仕訳の借方合計と貸方合計が一致しない。
    #[error("仕訳の貸借が一致しません")]
    Unbalanced {
        /// 借方合計。
        debit: Yen,
        /// 貸方合計。
        credit: Yen,
    },
    /// 期首残高の科目が重複している。
    #[error("期首残高の科目が重複しています: {0}")]
    DuplicateOpeningBalance(String),
    /// 期首残高の貸借合計が一致しない。
    #[error("期首残高の貸借が一致しません")]
    OpeningUnbalanced {
        /// 借方合計。
        debit: Yen,
        /// 貸方合計。
        credit: Yen,
    },
    /// 期首残高の会計年度が期待と異なる。
    #[error("期首残高の会計年度が一致しません: 期待 {expected}、実際 {actual}")]
    OpeningFiscalYearMismatch {
        /// 期待した会計年度。
        expected: i32,
        /// 実際の会計年度。
        actual: i32,
    },
}
