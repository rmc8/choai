//! 複式簿記の帳簿コア。
//!
//! 会計年度（暦年）、勘定科目、期首残高、仕訳の検証と `content_hash`、
//! 帳簿・決算書の純粋計算、帳簿整合の照合を提供する。
//! 永続化は [`crate`] ではなく `choai-store` が担う。

mod account;
pub mod assets;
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
    /// 固定資産名が空または長すぎる。
    #[error("固定資産名が不正です")]
    InvalidAssetName,
    /// 固定資産の取得価額が正でない。
    #[error("固定資産の取得価額は正の値である必要があります")]
    InvalidAcquisitionCost(Yen),
    /// 固定資産の耐用年数が 2..=50 の範囲外（未指定は 0）。
    #[error("固定資産の耐用年数が不正です: {0}")]
    InvalidUsefulLife(u16),
    /// 業務供用日が取得日より前。
    #[error("業務の用に供した日が取得日より前です")]
    InvalidServiceStartDate,
    /// 平成19年4月1日以前に取得した資産は対象外。
    #[error("平成19年4月1日以前に取得した固定資産は対象外です: {0}")]
    UnsupportedAcquisitionDate(crate::IsoDate),
    /// 資産区分・取得日に対して償却方法が選べない。
    #[error("資産区分 {class:?} では償却方法 {method:?} を選べません")]
    MethodNotAllowed {
        /// 資産区分。
        class: assets::AssetClass,
        /// 償却方法。
        method: assets::DepreciationMethod,
    },
    /// 取得価額の扱い（少額資産・特例など）が要件を満たさない。
    #[error("取得価額の扱いが不正です: {reason}")]
    PolicyNotAllowed {
        /// 対象の扱い。
        policy: assets::ExpensePolicy,
        /// 理由。
        reason: &'static str,
    },
    /// 少額減価償却資産の特例の取得価額上限を超える。
    #[error("少額減価償却資産の特例の取得価額上限を超えています: {cost:?} >= {threshold:?}")]
    SmallSpecialThresholdExceeded {
        /// 取得価額。
        cost: Yen,
        /// 取得日から決まる上限（未満）。
        threshold: Yen,
    },
    /// 同一年の少額減価償却資産の特例の合計が上限を超える。
    #[error("少額減価償却資産の特例の年上限を超えています: {service_year} 年 {total:?}")]
    SmallSpecialLimitExceeded {
        /// 業務供用年。
        service_year: i32,
        /// 合計取得価額。
        total: Yen,
    },
    /// 固定資産の勘定科目の区分が期待と異なる。
    #[error("勘定科目 {account_code} の区分が期待と異なります: 期待 {expected:?}")]
    AccountCategoryMismatch {
        /// 科目コード。
        account_code: String,
        /// 期待した区分。
        expected: AccountCategory,
    },
}
