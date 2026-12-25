use crate::ledger::{VerifyCode, VerifyIssue};

use super::SecuritiesError;
use super::income::{SecuritiesIncome, check_income};
use super::rsu::{RsuVest, check_rsu};
use super::transaction::{SecuritiesTransaction, check_transaction};
use super::types::{SecuritiesAccount, SecuritiesInstrument};

/// 証券台帳の整合を検査し、問題（空なら整合）を返す。
///
/// DB に依存しない。保存済みの値をそのまま受け取り、`new` と同じ制約・円換算を再実行して
/// 保存された円換算額と比較する。順序は取引 → 収益 → RSU、各表は id 昇順。
#[must_use]
pub fn verify_securities_records(
    accounts: &[SecuritiesAccount],
    instruments: &[SecuritiesInstrument],
    transactions: &[SecuritiesTransaction],
    income: &[SecuritiesIncome],
    rsu_vests: &[RsuVest],
) -> Vec<VerifyIssue> {
    let mut issues = Vec::new();
    let mut transactions: Vec<&SecuritiesTransaction> = transactions.iter().collect();
    transactions.sort_by_key(|tx| tx.id);
    for tx in transactions {
        verify_transaction(accounts, instruments, tx, &mut issues);
    }
    let mut income: Vec<&SecuritiesIncome> = income.iter().collect();
    income.sort_by_key(|item| item.id);
    for item in income {
        verify_income(accounts, instruments, item, &mut issues);
    }
    let mut rsu_vests: Vec<&RsuVest> = rsu_vests.iter().collect();
    rsu_vests.sort_by_key(|vest| vest.id);
    for vest in rsu_vests {
        verify_rsu_vest(accounts, instruments, vest, &mut issues);
    }
    issues
}

fn issue(code: VerifyCode, subject: String, message: String) -> VerifyIssue {
    VerifyIssue {
        code,
        subject,
        message,
    }
}

fn verify_transaction(
    accounts: &[SecuritiesAccount],
    instruments: &[SecuritiesInstrument],
    tx: &SecuritiesTransaction,
    issues: &mut Vec<VerifyIssue>,
) {
    let subject = format!("securities_transaction:{}", tx.id);
    let Some(account) = accounts.iter().find(|account| account.id == tx.account_id) else {
        issues.push(issue(
            VerifyCode::SecuritiesUnknownAccount,
            subject,
            format!("口座が存在しません: account_id={}", tx.account_id),
        ));
        return;
    };
    let Some(instrument) = instruments
        .iter()
        .find(|instrument| instrument.id == tx.instrument_id)
    else {
        issues.push(issue(
            VerifyCode::SecuritiesUnknownInstrument,
            subject,
            format!("銘柄が存在しません: instrument_id={}", tx.instrument_id),
        ));
        return;
    };
    match check_transaction(tx, instrument, account) {
        Ok((yen_gross_amount, yen_fee)) => {
            if yen_gross_amount != tx.yen_gross_amount || yen_fee != tx.yen_fee {
                issues.push(issue(
                    VerifyCode::SecuritiesYenMismatch,
                    subject,
                    format!(
                        "円換算額が再計算と一致しません: gross 保存={} 再計算={}, fee 保存={} 再計算={}",
                        tx.yen_gross_amount.as_i64(),
                        yen_gross_amount.as_i64(),
                        tx.yen_fee.as_i64(),
                        yen_fee.as_i64(),
                    ),
                ));
            }
        }
        Err(error) => issues.push(issue(map_error(&error), subject, error.to_string())),
    }
}

fn verify_income(
    accounts: &[SecuritiesAccount],
    instruments: &[SecuritiesInstrument],
    item: &SecuritiesIncome,
    issues: &mut Vec<VerifyIssue>,
) {
    let subject = format!("securities_income:{}", item.id);
    let Some(account) = accounts
        .iter()
        .find(|account| account.id == item.account_id)
    else {
        issues.push(issue(
            VerifyCode::SecuritiesUnknownAccount,
            subject,
            format!("口座が存在しません: account_id={}", item.account_id),
        ));
        return;
    };
    let Some(instrument) = instruments
        .iter()
        .find(|instrument| instrument.id == item.instrument_id)
    else {
        issues.push(issue(
            VerifyCode::SecuritiesUnknownInstrument,
            subject,
            format!("銘柄が存在しません: instrument_id={}", item.instrument_id),
        ));
        return;
    };
    match check_income(item, instrument, account) {
        Ok((yen_gross_amount, yen_foreign_tax)) => {
            if yen_gross_amount != item.yen_gross_amount || yen_foreign_tax != item.yen_foreign_tax
            {
                issues.push(issue(
                    VerifyCode::SecuritiesYenMismatch,
                    subject,
                    format!(
                        "円換算額が再計算と一致しません: gross 保存={} 再計算={}, foreign_tax 保存={} 再計算={}",
                        item.yen_gross_amount.as_i64(),
                        yen_gross_amount.as_i64(),
                        item.yen_foreign_tax.as_i64(),
                        yen_foreign_tax.as_i64(),
                    ),
                ));
            }
        }
        Err(error) => issues.push(issue(map_error(&error), subject, error.to_string())),
    }
}

fn verify_rsu_vest(
    accounts: &[SecuritiesAccount],
    instruments: &[SecuritiesInstrument],
    vest: &RsuVest,
    issues: &mut Vec<VerifyIssue>,
) {
    let subject = format!("rsu_vest:{}", vest.id);
    if !accounts.iter().any(|account| account.id == vest.account_id) {
        issues.push(issue(
            VerifyCode::SecuritiesUnknownAccount,
            subject,
            format!("口座が存在しません: account_id={}", vest.account_id),
        ));
        return;
    }
    let Some(instrument) = instruments
        .iter()
        .find(|instrument| instrument.id == vest.instrument_id)
    else {
        issues.push(issue(
            VerifyCode::SecuritiesUnknownInstrument,
            subject,
            format!("銘柄が存在しません: instrument_id={}", vest.instrument_id),
        ));
        return;
    };
    match check_rsu(vest, instrument) {
        Ok((yen_amount, yen_cost_amount, yen_foreign_tax)) => {
            if yen_amount != vest.yen_amount {
                issues.push(issue(
                    VerifyCode::SecuritiesYenMismatch,
                    subject.clone(),
                    format!(
                        "円換算額が再計算と一致しません: 保存={} 再計算={}",
                        vest.yen_amount.as_i64(),
                        yen_amount.as_i64(),
                    ),
                ));
            }
            if yen_cost_amount != vest.yen_cost_amount {
                issues.push(issue(
                    VerifyCode::SecuritiesRsuCostYenMismatch,
                    subject.clone(),
                    format!(
                        "取得費が再計算と一致しません: 保存={} 再計算={}",
                        vest.yen_cost_amount.as_i64(),
                        yen_cost_amount.as_i64(),
                    ),
                ));
            }
            if yen_foreign_tax != vest.yen_foreign_tax {
                issues.push(issue(
                    VerifyCode::SecuritiesRsuForeignTaxMismatch,
                    subject,
                    format!(
                        "RSU の外国源泉税の円換算が再計算と一致しません: 保存={} 再計算={}",
                        vest.yen_foreign_tax.as_i64(),
                        yen_foreign_tax.as_i64(),
                    ),
                ));
            }
        }
        Err(error) => issues.push(issue(map_error(&error), subject, error.to_string())),
    }
}

fn map_error(error: &SecuritiesError) -> VerifyCode {
    match error {
        SecuritiesError::CurrencyMismatch { .. } => VerifyCode::SecuritiesCurrencyMismatch,
        SecuritiesError::IncomeKindNotAllowed { .. } => VerifyCode::SecuritiesIncomeKindNotAllowed,
        SecuritiesError::WithholdingNotAllowed { .. } => {
            VerifyCode::SecuritiesWithholdingNotAllowed
        }
        SecuritiesError::ForeignTaxNotAllowed(_) => VerifyCode::SecuritiesForeignTaxNotAllowed,
        SecuritiesError::ForeignTaxExceedsGross { .. } => {
            VerifyCode::SecuritiesForeignTaxExceedsGross
        }
        SecuritiesError::RsuInstrumentNotAllowed(_) => {
            VerifyCode::SecuritiesRsuInstrumentNotAllowed
        }
        SecuritiesError::RateKindNotAllowed { .. } => VerifyCode::SecuritiesRateKindMismatch,
        SecuritiesError::ContractDateRequired => VerifyCode::SecuritiesContractDateMissing,
        SecuritiesError::ContractDateAfterTradeDate { .. } => {
            VerifyCode::SecuritiesContractDateAfterTradeDate
        }
        SecuritiesError::RsuCostRateRequired => VerifyCode::SecuritiesRsuCostRateMissing,
        _ => VerifyCode::SecuritiesInvalidField,
    }
}

#[cfg(test)]
mod tests;
