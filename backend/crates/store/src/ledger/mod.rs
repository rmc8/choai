//! 帳簿ドメイン（会計年度・勘定科目・期首残高・仕訳・帳簿・照合）の永続化。

mod accounts;
mod assets;
mod fiscal_years;
mod journals;
mod opening;
mod reports;
mod verify;

use crate::error::StoreError;
use choai_core::TaxYear;

pub use accounts::{
    delete_account, get_account, insert_account, list_accounts, update_account_name,
};
pub use assets::{
    create_fixed_asset, delete_fixed_asset, depreciation_schedule, get_fixed_asset,
    list_depreciation_posts, list_fixed_assets, post_depreciation, update_fixed_asset,
};
pub use fiscal_years::{
    create_fiscal_year, get_fiscal_year, list_fiscal_years, set_fiscal_year_status,
};
pub(crate) use journals::insert_journal_tx;
pub use journals::{create_journal, delete_journal, get_journal, list_journals, update_journal};
pub use opening::{list_opening_balances, set_opening_balances};
pub use reports::{balance_sheet, general_ledger, journal_book, profit_and_loss, trial_balance};
pub use verify::verify_ledger;

pub(crate) fn parse_tax_year(value: i64) -> Result<TaxYear, StoreError> {
    let year = i32::try_from(value)
        .map_err(|_| StoreError::InvalidData(format!("invalid tax year: {value}")))?;
    TaxYear::new(year).map_err(|err| StoreError::InvalidData(err.to_string()))
}
