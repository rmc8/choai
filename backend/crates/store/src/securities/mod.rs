//! 証券台帳（口座・銘柄・取引・収益・RSU 受給・繰越損失）の永続化。

use choai_core::{Currency, FxConversion, FxRounding, IsoDate, RateKind};

use crate::error::StoreError;

mod accounts;
mod carryover;
mod income;
mod instruments;
mod rsu;
mod transactions;

pub use accounts::{delete_account, get_account, insert_account, list_accounts};
pub use carryover::{
    delete_foreign_tax_carryover, delete_loss_carryover, list_foreign_tax_carryovers,
    list_loss_carryovers, upsert_foreign_tax_carryover, upsert_loss_carryover,
};
pub use income::{delete_income, get_income, insert_income, list_income};
pub use instruments::{delete_instrument, get_instrument, insert_instrument, list_instruments};
pub use rsu::{delete_rsu_vest, get_rsu_vest, insert_rsu_vest, list_rsu_vests};
pub use transactions::{
    delete_transaction, get_transaction, insert_transaction, list_transactions,
};

const ACCOUNT_SELECT: &str = "SELECT id, name, broker, kind FROM securities_accounts";
const INSTRUMENT_SELECT: &str =
    "SELECT id, symbol, name, kind, currency FROM securities_instruments";
const TRANSACTION_SELECT: &str =
    "SELECT id, account_id, instrument_id, kind, trade_date, contract_date, quantity, price_minor,
            gross_minor, fee_minor, currency, fx_rate_date, fx_kind, fx_source, fx_numerator,
            fx_denominator, fx_rounding, yen_gross_amount, yen_fee, withholding_tax, memo
     FROM securities_transactions";
const INCOME_SELECT: &str =
    "SELECT id, account_id, instrument_id, kind, paid_on, gross_minor, foreign_tax_minor,
            currency, fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
            yen_gross_amount, yen_foreign_tax, withholding_tax, memo
     FROM securities_income";
const RSU_SELECT: &str =
    "SELECT id, account_id, instrument_id, vested_on, shares, fair_value_minor, gross_minor,
            currency, fx_rate_date, fx_kind, fx_source, fx_numerator, fx_denominator, fx_rounding,
            cost_fx_rate_date, cost_fx_kind, cost_fx_source, cost_fx_numerator, cost_fx_denominator,
            cost_fx_rounding, yen_amount, yen_cost_amount, foreign_tax_minor, yen_foreign_tax, memo
     FROM rsu_vests";

type FxRow = (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
);

type TransactionRow = (
    i64,
    i64,
    i64,
    String,
    String,
    Option<String>,
    i64,
    Option<i64>,
    i64,
    i64,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
    i64,
    i64,
    i64,
    Option<String>,
);

fn parse_date(value: &str) -> Result<IsoDate, StoreError> {
    IsoDate::new(value).map_err(|err| StoreError::InvalidData(err.to_string()))
}

fn parse_currency(value: &str) -> Result<Currency, StoreError> {
    Currency::parse_code(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid currency: {value}")))
}

fn parse_rate_kind(value: &str) -> Result<RateKind, StoreError> {
    RateKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid rate kind: {value}")))
}

fn rounding_str(rounding: FxRounding) -> &'static str {
    if rounding == FxRounding::Floor {
        "floor"
    } else {
        "ceil"
    }
}

fn parse_rounding(value: &str) -> Result<FxRounding, StoreError> {
    match value {
        "floor" => Ok(FxRounding::Floor),
        "ceil" => Ok(FxRounding::Ceil),
        other => Err(StoreError::InvalidData(format!(
            "invalid fx rounding: {other}"
        ))),
    }
}

fn parse_fx(row: FxRow) -> Result<Option<FxConversion>, StoreError> {
    match row {
        (None, None, None, None, None, None) => Ok(None),
        (
            Some(rate_date),
            Some(kind),
            Some(source),
            Some(numerator),
            Some(denominator),
            Some(rounding),
        ) => Ok(Some(FxConversion {
            rate_date: parse_date(&rate_date)?,
            kind: parse_rate_kind(&kind)?,
            source,
            numerator,
            denominator,
            rounding: parse_rounding(&rounding)?,
        })),
        _ => Err(StoreError::InvalidData(
            "fx conversion columns are incomplete".to_owned(),
        )),
    }
}

type FxColumns<'a> = (
    Option<&'a str>,
    Option<&'a str>,
    Option<&'a str>,
    Option<i64>,
    Option<i64>,
    Option<&'a str>,
);

fn fx_columns(fx: Option<&FxConversion>) -> FxColumns<'_> {
    match fx {
        Some(fx) => (
            Some(fx.rate_date.as_str()),
            Some(fx.kind.as_str()),
            Some(fx.source.as_str()),
            Some(fx.numerator),
            Some(fx.denominator),
            Some(rounding_str(fx.rounding)),
        ),
        None => (None, None, None, None, None, None),
    }
}

fn parse_account_kind(value: &str) -> Result<choai_core::securities::AccountKind, StoreError> {
    choai_core::securities::AccountKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid account kind: {value}")))
}

fn parse_instrument_kind(
    value: &str,
) -> Result<choai_core::securities::InstrumentKind, StoreError> {
    choai_core::securities::InstrumentKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid instrument kind: {value}")))
}

fn parse_transaction_kind(
    value: &str,
) -> Result<choai_core::securities::TransactionKind, StoreError> {
    choai_core::securities::TransactionKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid transaction kind: {value}")))
}

fn parse_income_kind(value: &str) -> Result<choai_core::securities::IncomeKind, StoreError> {
    choai_core::securities::IncomeKind::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid income kind: {value}")))
}
