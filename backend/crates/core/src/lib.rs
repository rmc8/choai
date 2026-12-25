//! `choai` の共通ドメイン型。
//!
//! 金額（円・外貨）、端数処理、為替レート、会計年、出典メタデータを提供する。
//! IO・DB・ネットワークを持たない純粋なクレート。
//!
//! # 例
//!
//! ```rust
//! # fn main() -> Result<(), Box<dyn std::error::Error>> {
//! use choai_core::{Currency, ExchangeRate, FxAmount, Yen, floor_to};
//!
//! assert_eq!(floor_to(Yen::new(1_500), 1_000)?, Yen::new(1_000));
//! let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100)?;
//! let yen = rate
//!     .convert_floor(FxAmount::new(Currency::Usd, 10_000))?
//!     .as_yen()?;
//! assert_eq!(yen, Yen::new(15_025));
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::float_arithmetic)]

mod currency;
mod date;
mod error;
mod exchange_rate;
pub mod filing;
mod fx;
pub mod imports;
pub mod ledger;
mod money;
mod rounding;
pub mod securities;
mod source;
pub mod tax;
mod tax_year;

pub use currency::{Currency, FxAmount};
pub use date::IsoDate;
pub use error::KernelError;
pub use exchange_rate::ExchangeRate;
pub use filing::{
    FieldId, FilingError, FilingField, FilingForm, FilingMapping, FilingMappingInput, map_filing,
};
pub use fx::{
    FxError, FxRate, FxRounding, NewFxRate, RateCsvRow, RateKind, RateOrigin, RateRequest,
    RateSelection, convert_to_jpy, parse_rates_csv, select_rate, ttm_from_tts_ttb,
};
pub use imports::{
    AmountLayout, CandidateStatus, ColumnRef, CsvEncoding, CsvImportProfile, ImportCandidate,
    ImportPreview, ImportRowError, ImportSummary, ImportsError, SourceKind, invalid_rows,
    parse_csv_date, parse_yen_amount, preview_csv,
};
pub use ledger::{
    Account, AccountBalanceRow, AccountCategory, BalanceSheet, FiscalYear, FiscalYearStatus,
    GeneralLedger, GeneralLedgerEntry, Journal, JournalBook, JournalLine, LedgerError, NewJournal,
    OpeningBalance, ProfitAndLoss, Side, TaxCategory, TrialBalance, TrialBalanceRow,
    ValidatedJournal, VerificationReport, VerifyCode, VerifyIssue, balance_sheet,
    compute_content_hash, fiscal_year_bounds, fiscal_year_of, general_ledger, journal_book,
    profit_and_loss, trial_balance, validate_journal, validate_opening_balances, verify_records,
};
pub use money::Yen;
pub use rounding::{ceil_to, floor_to, mul_div_ceil, mul_div_floor};
pub use securities::{
    AccountKind, AccountReporting, CarryoverLoss, CarryoverUsed, DisposalGroup, DisposalRules,
    DisposalTaxInput, DisposalTaxResult, DividendBreakdown, DividendGroup, DividendTaxation,
    DividendTaxationEntry, DividendTaxationMethod, FxConversion, IncomeKind, InstrumentKind,
    ListedSecuritiesTaxInput, ListedSecuritiesTaxResult, NewRsuVest, NewSecuritiesAccount,
    NewSecuritiesIncome, NewSecuritiesInstrument, NewSecuritiesTransaction, RecordKind, RsuVest,
    SecuritiesAccount, SecuritiesError, SecuritiesIncome, SecuritiesInstrument,
    SecuritiesTransaction, TransactionKind, allowed_rate_kinds, calculate_disposal_tax,
    calculate_listed_securities_tax, disposal_rules, to_yen, validate_account, validate_instrument,
    verify_securities_records,
};
pub use source::SourceRef;
pub use tax_year::TaxYear;
