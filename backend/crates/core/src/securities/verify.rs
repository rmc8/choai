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
        Ok((yen_amount, yen_cost_amount)) => {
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
                    subject,
                    format!(
                        "取得費が再計算と一致しません: 保存={} 再計算={}",
                        vest.yen_cost_amount.as_i64(),
                        yen_cost_amount.as_i64(),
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
mod tests {
    use crate::fx::{FxRounding, RateKind};
    use crate::securities::FxConversion;
    use crate::securities::types::{
        AccountKind, IncomeKind, InstrumentKind, SecuritiesAccount, SecuritiesInstrument,
        TransactionKind,
    };
    use crate::securities::{
        NewRsuVest, NewSecuritiesIncome, NewSecuritiesTransaction, RsuVest, SecuritiesIncome,
        SecuritiesTransaction,
    };
    use crate::{Currency, FxAmount, IsoDate, Yen};

    use super::*;

    fn date(value: &str) -> IsoDate {
        IsoDate::new(value).unwrap()
    }

    fn account(id: i64, kind: AccountKind) -> SecuritiesAccount {
        SecuritiesAccount {
            id,
            name: format!("口座{id}"),
            broker: "証券会社".to_owned(),
            kind,
        }
    }

    fn instrument(id: i64, kind: InstrumentKind, currency: Currency) -> SecuritiesInstrument {
        SecuritiesInstrument {
            id,
            symbol: format!("SYM{id}"),
            name: format!("銘柄{id}"),
            kind,
            currency,
        }
    }

    fn fx(rounding: FxRounding) -> FxConversion {
        FxConversion {
            rate_date: date("2026-12-23"),
            kind: RateKind::Ttm,
            source: "mufg".to_owned(),
            numerator: 15_025,
            denominator: 100,
            rounding,
        }
    }

    fn fx_kind(kind: RateKind, rounding: FxRounding) -> FxConversion {
        FxConversion {
            kind,
            ..fx(rounding)
        }
    }

    fn usd_tx(
        id: i64,
        account: &SecuritiesAccount,
        instrument: &SecuritiesInstrument,
    ) -> SecuritiesTransaction {
        SecuritiesTransaction::new(
            id,
            NewSecuritiesTransaction {
                account_id: account.id,
                instrument_id: instrument.id,
                kind: TransactionKind::Sell,
                trade_date: date("2026-12-24"),
                contract_date: Some(date("2026-12-23")),
                quantity: 10,
                price: None,
                gross_amount: FxAmount::new(Currency::Usd, 120_000),
                fee: FxAmount::new(Currency::Usd, 100),
                fx: Some(fx_kind(RateKind::Ttb, FxRounding::Floor)),
                withholding_tax: Yen::ZERO,
                memo: None,
            },
            instrument,
            account,
        )
        .unwrap()
    }

    fn usd_income(
        id: i64,
        account: &SecuritiesAccount,
        instrument: &SecuritiesInstrument,
    ) -> SecuritiesIncome {
        SecuritiesIncome::new(
            id,
            NewSecuritiesIncome {
                account_id: account.id,
                instrument_id: instrument.id,
                kind: IncomeKind::Dividend,
                paid_on: date("2026-12-23"),
                gross_amount: FxAmount::new(Currency::Usd, 10_000),
                foreign_tax: FxAmount::new(Currency::Usd, 1_000),
                fx: Some(fx(FxRounding::Floor)),
                withholding_tax: Yen::new(1_000),
                memo: None,
            },
            instrument,
            account,
        )
        .unwrap()
    }

    fn usd_rsu(id: i64, account: &SecuritiesAccount, instrument: &SecuritiesInstrument) -> RsuVest {
        RsuVest::new(
            id,
            NewRsuVest {
                account_id: account.id,
                instrument_id: instrument.id,
                vested_on: date("2026-12-23"),
                shares: 10,
                fair_value: Some(FxAmount::new(Currency::Usd, 12_000)),
                gross_amount: FxAmount::new(Currency::Usd, 120_000),
                fx: Some(fx(FxRounding::Floor)),
                cost_fx: Some(fx_kind(RateKind::Tts, FxRounding::Floor)),
                memo: None,
            },
            instrument,
        )
        .unwrap()
    }

    #[test]
    fn consistent_records_have_no_issues() {
        let accounts = vec![
            account(1, AccountKind::General),
            account(2, AccountKind::SpecifiedWithholding),
        ];
        let instruments = vec![
            instrument(10, InstrumentKind::ForeignListedStock, Currency::Usd),
            instrument(11, InstrumentKind::ListedStock, Currency::Jpy),
        ];
        let transactions = vec![usd_tx(1, &accounts[0], &instruments[0])];
        let income = vec![usd_income(1, &accounts[1], &instruments[0])];
        let rsu_vests = vec![usd_rsu(1, &accounts[1], &instruments[0])];
        let issues =
            verify_securities_records(&accounts, &instruments, &transactions, &income, &rsu_vests);
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn detects_tampered_yen_gross_amount() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![instrument(
            10,
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        )];
        let mut tx = usd_tx(1, &accounts[0], &instruments[0]);
        tx.yen_gross_amount = Yen::new(1);
        let issues = verify_securities_records(&accounts, &instruments, &[tx], &[], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesYenMismatch);
        assert_eq!(issues[0].subject, "securities_transaction:1");
        assert!(
            issues[0].message.contains("180300"),
            "{}",
            issues[0].message
        );
    }

    #[test]
    fn detects_tampered_yen_fee_and_income_and_rsu() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![instrument(
            10,
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        )];
        let mut tx = usd_tx(1, &accounts[0], &instruments[0]);
        tx.yen_fee = Yen::new(999);
        let mut income = usd_income(2, &accounts[0], &instruments[0]);
        income.yen_foreign_tax = Yen::new(999);
        let mut vest = usd_rsu(3, &accounts[0], &instruments[0]);
        vest.yen_amount = Yen::new(999);
        let issues = verify_securities_records(&accounts, &instruments, &[tx], &[income], &[vest]);
        let codes: Vec<VerifyCode> = issues.iter().map(|issue| issue.code).collect();
        assert_eq!(
            codes,
            vec![
                VerifyCode::SecuritiesYenMismatch,
                VerifyCode::SecuritiesYenMismatch,
                VerifyCode::SecuritiesYenMismatch,
            ]
        );
        assert_eq!(issues[0].subject, "securities_transaction:1");
        assert_eq!(issues[1].subject, "securities_income:2");
        assert_eq!(issues[2].subject, "rsu_vest:3");
    }

    #[test]
    fn detects_unknown_account_and_instrument() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![instrument(
            10,
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        )];
        let tx = usd_tx(1, &accounts[0], &instruments[0]);
        let mut missing_account = tx.clone();
        missing_account.account_id = 99;
        let mut missing_instrument = tx;
        missing_instrument.instrument_id = 99;
        let issues = verify_securities_records(
            &accounts,
            &instruments,
            &[missing_account, missing_instrument],
            &[],
            &[],
        );
        assert_eq!(issues.len(), 2, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesUnknownAccount);
        assert_eq!(issues[1].code, VerifyCode::SecuritiesUnknownInstrument);
    }

    #[test]
    fn detects_currency_mismatch_and_missing_rate() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![
            instrument(10, InstrumentKind::ForeignListedStock, Currency::Usd),
            instrument(11, InstrumentKind::ListedStock, Currency::Jpy),
        ];
        let tx = usd_tx(1, &accounts[0], &instruments[0]);
        // 銘柄の通貨を JPY に差し替えると CurrencyMismatch。
        let wrong_currency = vec![instrument(10, InstrumentKind::ListedStock, Currency::Jpy)];
        let issues = verify_securities_records(
            &accounts,
            &wrong_currency,
            std::slice::from_ref(&tx),
            &[],
            &[],
        );
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesCurrencyMismatch);

        // レートを消して保存した場合（RateRequired）。
        let mut no_rate = tx;
        no_rate.fx = None;
        let issues = verify_securities_records(&accounts, &instruments, &[no_rate], &[], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesInvalidField);
        assert!(
            issues[0].message.contains("為替レート"),
            "{}",
            issues[0].message
        );
    }

    #[test]
    fn detects_income_kind_not_allowed_and_withholding_and_foreign_tax() {
        let accounts = vec![account(1, AccountKind::Nisa)];
        // 検証対象の不正な記録を作るため、`new` は非課税でない口座で通してから口座区分だけ差し替える。
        let builder = account(1, AccountKind::General);
        let instruments = vec![
            instrument(10, InstrumentKind::ForeignListedStock, Currency::Usd),
            instrument(11, InstrumentKind::ListedStock, Currency::Jpy),
            instrument(12, InstrumentKind::MutualFund, Currency::Jpy),
        ];
        // NISA に源泉徴収税額がある収益。
        let mut nisa_income = usd_income(1, &builder, &instruments[0]);
        nisa_income.withholding_tax = Yen::new(100);
        let issues = verify_securities_records(&accounts, &instruments, &[], &[nisa_income], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesWithholdingNotAllowed);

        // 銘柄区分に許されない収益区分（ListedStock に FundDistribution）。
        let mut wrong_kind = usd_income(2, &builder, &instruments[0]);
        wrong_kind.instrument_id = 11;
        wrong_kind.gross_amount = FxAmount::new(Currency::Jpy, 10_000);
        wrong_kind.foreign_tax = FxAmount::new(Currency::Jpy, 0);
        wrong_kind.fx = None;
        wrong_kind.withholding_tax = Yen::ZERO;
        wrong_kind.kind = IncomeKind::FundDistribution;
        let issues = verify_securities_records(&accounts, &instruments, &[], &[wrong_kind], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesIncomeKindNotAllowed);

        // 外国上場株式等以外への外国源泉税。
        let mut bad_foreign = usd_income(3, &builder, &instruments[0]);
        bad_foreign.instrument_id = 11;
        bad_foreign.gross_amount = FxAmount::new(Currency::Jpy, 10_000);
        bad_foreign.foreign_tax = FxAmount::new(Currency::Jpy, 500);
        bad_foreign.fx = None;
        bad_foreign.withholding_tax = Yen::ZERO;
        let issues = verify_securities_records(&accounts, &instruments, &[], &[bad_foreign], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesForeignTaxNotAllowed);
    }

    #[test]
    fn detects_foreign_tax_exceeds_gross() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![instrument(
            10,
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        )];
        let mut income = usd_income(1, &accounts[0], &instruments[0]);
        income.foreign_tax = FxAmount::new(Currency::Usd, 10_001);
        let issues = verify_securities_records(&accounts, &instruments, &[], &[income], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesForeignTaxExceedsGross);
    }

    #[test]
    fn detects_rsu_on_fund() {
        let accounts = vec![account(1, AccountKind::General)];
        let builder = instrument(11, InstrumentKind::ListedStock, Currency::Jpy);
        let instruments = vec![
            builder.clone(),
            instrument(12, InstrumentKind::MutualFund, Currency::Jpy),
        ];
        let mut vest = RsuVest::new(
            1,
            NewRsuVest {
                account_id: 1,
                instrument_id: 11,
                vested_on: date("2026-12-23"),
                shares: 10,
                fair_value: None,
                gross_amount: FxAmount::new(Currency::Jpy, 100_000),
                fx: None,
                cost_fx: None,
                memo: None,
            },
            &builder,
        )
        .unwrap();
        vest.instrument_id = 12;
        let issues = verify_securities_records(&accounts, &instruments, &[], &[], &[vest]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(
            issues[0].code,
            VerifyCode::SecuritiesRsuInstrumentNotAllowed
        );
    }

    #[test]
    fn output_order_is_stable_by_id() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![instrument(
            10,
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        )];
        let mut a = usd_tx(5, &accounts[0], &instruments[0]);
        a.yen_gross_amount = Yen::new(1);
        let mut b = usd_tx(2, &accounts[0], &instruments[0]);
        b.yen_gross_amount = Yen::new(1);
        let issues = verify_securities_records(&accounts, &instruments, &[a, b], &[], &[]);
        assert_eq!(issues.len(), 2);
        assert_eq!(issues[0].subject, "securities_transaction:2");
        assert_eq!(issues[1].subject, "securities_transaction:5");
    }

    #[test]
    fn detects_rate_kind_and_contract_date_and_rsu_cost_issues() {
        let accounts = vec![account(1, AccountKind::General)];
        let instruments = vec![instrument(
            10,
            InstrumentKind::ForeignListedStock,
            Currency::Usd,
        )];

        // 売却に TTM（旧第 1 ゲートの記録）。
        let mut wrong_kind = usd_tx(1, &accounts[0], &instruments[0]);
        wrong_kind.fx = Some(fx(FxRounding::Floor));
        let issues = verify_securities_records(&accounts, &instruments, &[wrong_kind], &[], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesRateKindMismatch);

        // 約定日なし。
        let mut missing_contract = usd_tx(2, &accounts[0], &instruments[0]);
        missing_contract.contract_date = None;
        let issues =
            verify_securities_records(&accounts, &instruments, &[missing_contract], &[], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesContractDateMissing);

        // 約定日が受渡日より後。
        let mut after_trade = usd_tx(3, &accounts[0], &instruments[0]);
        after_trade.trade_date = date("2026-12-22");
        let issues = verify_securities_records(&accounts, &instruments, &[after_trade], &[], &[]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(
            issues[0].code,
            VerifyCode::SecuritiesContractDateAfterTradeDate
        );

        // RSU の取得費レートなし。
        let mut no_cost_rate = usd_rsu(4, &accounts[0], &instruments[0]);
        no_cost_rate.cost_fx = None;
        let issues = verify_securities_records(&accounts, &instruments, &[], &[], &[no_cost_rate]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesRsuCostRateMissing);

        // RSU の取得費の改ざん。
        let mut tampered_cost = usd_rsu(5, &accounts[0], &instruments[0]);
        tampered_cost.yen_cost_amount = Yen::new(1);
        let issues = verify_securities_records(&accounts, &instruments, &[], &[], &[tampered_cost]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, VerifyCode::SecuritiesRsuCostYenMismatch);
        assert_eq!(issues[0].subject, "rsu_vest:5");
    }
}
