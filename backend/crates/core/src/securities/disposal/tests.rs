use super::*;
use crate::{Currency, FxAmount, IsoDate};

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn year(year: i32) -> TaxYear {
    TaxYear::new(year).unwrap()
}

fn account(id: i64, kind: AccountKind) -> SecuritiesAccount {
    SecuritiesAccount {
        id,
        name: format!("口座{id}"),
        broker: "証券会社".to_owned(),
        kind,
    }
}

fn jpy_instrument(id: i64, kind: InstrumentKind) -> SecuritiesInstrument {
    SecuritiesInstrument {
        id,
        symbol: format!("JP{id}"),
        name: format!("銘柄{id}"),
        kind,
        currency: Currency::Jpy,
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "テストの呼び出しを 1 行で読めるようにする"
)]
fn jpy_tx(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    kind: TransactionKind,
    trade_date: &str,
    quantity: i64,
    gross: i64,
    fee: i64,
    withholding: i64,
) -> SecuritiesTransaction {
    SecuritiesTransaction {
        id,
        account_id,
        instrument_id,
        kind,
        trade_date: date(trade_date),
        contract_date: None,
        quantity,
        price: None,
        gross_amount: FxAmount::new(Currency::Jpy, gross),
        fee: FxAmount::new(Currency::Jpy, fee),
        fx: None,
        yen_gross_amount: Yen::new(gross),
        yen_fee: Yen::new(fee),
        withholding_tax: Yen::new(withholding),
        memo: None,
    }
}

fn jpy_rsu(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    vested_on: &str,
    shares: i64,
    gross: i64,
) -> RsuVest {
    RsuVest {
        id,
        account_id,
        instrument_id,
        vested_on: date(vested_on),
        shares,
        fair_value: None,
        gross_amount: FxAmount::new(Currency::Jpy, gross),
        fx: None,
        cost_fx: None,
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        yen_foreign_tax: Yen::ZERO,
        yen_amount: Yen::new(gross),
        yen_cost_amount: Yen::new(gross),
        memo: None,
    }
}

fn input<'a>(
    accounts: &'a [SecuritiesAccount],
    instruments: &'a [SecuritiesInstrument],
    transactions: &'a [SecuritiesTransaction],
    rsu_vests: &'a [RsuVest],
    reporting: &'a [(i64, AccountReporting)],
) -> DisposalTaxInput<'a> {
    DisposalTaxInput {
        tax_year: year(2026),
        accounts,
        instruments,
        transactions,
        rsu_vests,
        income: &[],
        reporting,
    }
}

#[test]
fn rules_cover_only_2025_and_2026() {
    assert!(disposal_rules(year(2025)).is_ok());
    assert!(disposal_rules(year(2026)).is_ok());
    assert_eq!(
        disposal_rules(year(2024)).unwrap_err(),
        SecuritiesError::UnsupportedTaxYear(2024)
    );
}

#[test]
fn nta_example_average_cost_rounded_up_per_unit() {
    // No.1466 の計算例: 4,000,000 円 / 4,000 株 + 1,700,000 円 / 3,000 株、
    // 1 単位当たり単価 = (4,000,000 + 1,700,000) / 7,000 = 814.285… → 815 円、
    // 3,000 株の取得費 = 815 × 3,000 = 2,445,000 円。
    let accounts = [account(1, AccountKind::General)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-03-01",
            4_000,
            4_000_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Buy,
            "2025-06-01",
            3_000,
            1_700_000,
            0,
            0,
        ),
        jpy_tx(
            3,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-01",
            3_000,
            3_000_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.groups.len(), 1);
    let group = &result.groups[0];
    assert_eq!(group.account_id, None);
    assert_eq!(group.acquisition_cost, Yen::new(2_445_000));
    assert_eq!(group.proceeds, Yen::new(3_000_000));
    assert_eq!(group.gain, Yen::new(555_000));
    assert_eq!(group.remaining_quantity, 4_000);
    assert_eq!(result.listed_gain, Yen::new(555_000));
}

#[test]
fn buy_fee_is_capitalized_and_sell_fee_is_deducted() {
    let accounts = [account(1, AccountKind::SpecifiedNoWithholding)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            1_000_000,
            500,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            40,
            500_000,
            200,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    let group = &result.groups[0];
    // 取得価額 1,000,500 / 100 = 10,005 円 × 40 = 400,200 円。
    assert_eq!(group.acquisition_cost, Yen::new(400_200));
    assert_eq!(group.transfer_fees, Yen::new(200));
    assert_eq!(group.gain, Yen::new(500_000 - 400_200 - 200));
    assert!(group.reported);
}

#[test]
fn loss_is_negative_gain_and_total_loss_is_negative() {
    let accounts = [account(1, AccountKind::SpecifiedNoWithholding)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            1_000_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            100,
            900_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.listed_gain, Yen::new(-100_000));
    assert_eq!(result.groups[0].gain, Yen::new(-100_000));
    assert_eq!(result.groups[0].remaining_quantity, 0);
    assert_eq!(result.groups[0].acquisition_cost_remaining, Yen::ZERO);
}

#[test]
fn general_accounts_are_pooled_by_instrument_across_accounts() {
    let accounts = [
        account(1, AccountKind::General),
        account(2, AccountKind::General),
    ];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            2,
            10,
            TransactionKind::Buy,
            "2026-01-20",
            100,
            300_000,
            0,
            0,
        ),
        jpy_tx(
            3,
            2,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            50,
            150_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.groups.len(), 1);
    let group = &result.groups[0];
    assert_eq!(group.account_id, None);
    // 平均 2,000 円 × 50 = 100,000 円。口座 2 だけの保有 100,000 円では計算されない。
    assert_eq!(group.acquisition_cost, Yen::new(100_000));
    assert_eq!(group.gain, Yen::new(50_000));
    assert_eq!(group.remaining_quantity, 150);
}

#[test]
fn specified_accounts_are_separate_by_account() {
    let accounts = [
        account(1, AccountKind::SpecifiedNoWithholding),
        account(2, AccountKind::SpecifiedNoWithholding),
    ];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            10,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            2,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            10,
            200_000,
            0,
            0,
        ),
        jpy_tx(
            3,
            2,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            10,
            250_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.groups.len(), 2);
    assert_eq!(result.groups[0].account_id, Some(1));
    assert_eq!(result.groups[0].gain, Yen::ZERO);
    assert_eq!(result.groups[0].remaining_quantity, 10);
    assert_eq!(result.groups[1].account_id, Some(2));
    assert_eq!(result.groups[1].gain, Yen::new(50_000));
    assert_eq!(result.listed_gain, Yen::new(50_000));
}

#[test]
fn nisa_is_not_reported() {
    let accounts = [account(1, AccountKind::Nisa)];
    let instruments = [jpy_instrument(10, InstrumentKind::MutualFund)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            100,
            150_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.groups.len(), 1);
    assert!(!result.groups[0].reported);
    assert_eq!(result.groups[0].gain, Yen::new(50_000));
    assert_eq!(result.listed_gain, Yen::ZERO);
    assert_eq!(result.reported_withholding_tax, Yen::ZERO);
}

#[test]
fn specified_withholding_is_reported_or_omitted_per_account() {
    let accounts = [
        account(1, AccountKind::SpecifiedWithholding),
        account(2, AccountKind::SpecifiedWithholding),
    ];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            100,
            150_000,
            0,
            10_192,
        ),
        jpy_tx(
            3,
            2,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            200_000,
            0,
            0,
        ),
        jpy_tx(
            4,
            2,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            100,
            250_000,
            0,
            10_192,
        ),
    ];
    let reporting = [(2, AccountReporting::Omit)];
    let result = calculate_disposal_tax(&input(
        &accounts,
        &instruments,
        &transactions,
        &[],
        &reporting,
    ))
    .unwrap();
    assert_eq!(result.groups.len(), 2);
    assert!(result.groups[0].reported);
    assert_eq!(result.groups[0].withholding_tax, Yen::new(10_192));
    assert!(!result.groups[1].reported);
    assert_eq!(result.groups[1].reporting, AccountReporting::Omit);
    assert_eq!(result.groups[1].gain, Yen::new(50_000));
    assert_eq!(result.listed_gain, Yen::new(50_000));
    assert_eq!(result.reported_withholding_tax, Yen::new(10_192));
}

#[test]
fn omit_is_rejected_for_non_withholding_accounts() {
    let accounts = [
        account(1, AccountKind::General),
        account(2, AccountKind::Nisa),
        account(3, AccountKind::SpecifiedNoWithholding),
    ];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    for account in &accounts {
        let entry = [(account.id, AccountReporting::Omit)];
        let error =
            calculate_disposal_tax(&input(&accounts, &instruments, &[], &[], &entry)).unwrap_err();
        assert_eq!(
            error,
            SecuritiesError::OmitNotAllowed {
                account_id: account.id,
                account_kind: account.kind.as_str(),
            }
        );
    }
}

#[test]
fn reporting_duplicate_and_unknown_account_are_rejected() {
    let accounts = [account(1, AccountKind::SpecifiedWithholding)];
    let instruments: [SecuritiesInstrument; 0] = [];
    let duplicated = [(1, AccountReporting::Report), (1, AccountReporting::Omit)];
    let error =
        calculate_disposal_tax(&input(&accounts, &instruments, &[], &[], &duplicated)).unwrap_err();
    assert_eq!(error, SecuritiesError::DuplicateReporting { account_id: 1 });

    let unknown = [(99, AccountReporting::Report)];
    let error =
        calculate_disposal_tax(&input(&accounts, &instruments, &[], &[], &unknown)).unwrap_err();
    assert_eq!(error, SecuritiesError::UnknownAccount { account_id: 99 });
}

#[test]
fn rsu_is_an_acquisition_event_and_salary_revenue_is_summed() {
    let accounts = [account(1, AccountKind::SpecifiedNoWithholding)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let rsu_vests = [jpy_rsu(1, 1, 10, "2026-02-10", 10, 50_000)];
    let transactions = [jpy_tx(
        2,
        1,
        10,
        TransactionKind::Sell,
        "2026-06-10",
        10,
        60_000,
        0,
        0,
    )];
    let result = calculate_disposal_tax(&input(
        &accounts,
        &instruments,
        &transactions,
        &rsu_vests,
        &[],
    ))
    .unwrap();
    let group = &result.groups[0];
    assert_eq!(group.acquisition_cost, Yen::new(50_000));
    assert_eq!(group.gain, Yen::new(10_000));
    assert_eq!(result.rsu_salary_revenue, Yen::new(50_000));
}

#[test]
fn sell_before_buy_is_insufficient_quantity() {
    let accounts = [account(1, AccountKind::SpecifiedNoWithholding)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            10,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-06-10",
            11,
            100_000,
            0,
            0,
        ),
    ];
    let error = calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
        .unwrap_err();
    assert_eq!(
        error,
        SecuritiesError::InsufficientQuantity {
            account_id: 1,
            instrument_id: 10,
            requested: 11,
            held: 10,
        }
    );
}

#[test]
fn previous_year_buys_count_for_cost_and_later_years_are_ignored() {
    let accounts = [account(1, AccountKind::SpecifiedNoWithholding)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2025-12-01",
            100,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-01-05",
            100,
            120_000,
            0,
            0,
        ),
        jpy_tx(
            3,
            1,
            10,
            TransactionKind::Buy,
            "2027-01-05",
            100,
            100_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.listed_gain, Yen::new(20_000));
    assert!(
        result.assumptions[0].contains("1 件"),
        "{:?}",
        result.assumptions
    );
}

#[test]
fn decimals_are_truncated_per_period_and_result_has_metadata() {
    let accounts = [account(1, AccountKind::General)];
    let instruments = [jpy_instrument(10, InstrumentKind::ListedStock)];
    // 1 株当たり 10,000 円で 3 株 → 単価 3,333.33 円 → 切上げ 3,334 円。
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            3,
            10_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            1,
            5_000,
            0,
            0,
        ),
    ];
    let result =
        calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[])).unwrap();
    assert_eq!(result.groups[0].acquisition_cost, Yen::new(3_334));
    assert_eq!(result.groups[0].gain, Yen::new(1_666));
    assert_eq!(result.sources.len(), 6);
    assert!(result.sources.iter().all(|s| s.checked == "2026-12-25"));
    assert_eq!(result.disclaimer, DISCLAIMER);
    assert_eq!(result.general_gain, Yen::ZERO);
}

fn jpy_special_return(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    paid_on: &str,
    gross: i64,
) -> SecuritiesIncome {
    SecuritiesIncome {
        id,
        account_id,
        instrument_id,
        kind: IncomeKind::SpecialReturn,
        paid_on: date(paid_on),
        gross_amount: FxAmount::new(Currency::Jpy, gross),
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        fx: None,
        yen_gross_amount: Yen::new(gross),
        yen_foreign_tax: Yen::ZERO,
        withholding_tax: Yen::ZERO,
        memo: None,
    }
}

#[test]
fn special_return_reduces_acquisition_cost_before_sale() {
    let accounts = [account(1, AccountKind::SpecifiedNoWithholding)];
    let instruments = [jpy_instrument(10, InstrumentKind::MutualFund)];
    let transactions = [
        jpy_tx(
            1,
            1,
            10,
            TransactionKind::Buy,
            "2026-01-10",
            100,
            100_000,
            0,
            0,
        ),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-06-10",
            50,
            60_000,
            0,
            0,
        ),
    ];
    let income = [jpy_special_return(1, 1, 10, "2026-03-10", 20_000)];
    let form = DisposalTaxInput {
        tax_year: year(2026),
        accounts: &accounts,
        instruments: &instruments,
        transactions: &transactions,
        rsu_vests: &[],
        income: &income,
        reporting: &[],
    };
    let result = calculate_disposal_tax(&form).unwrap();
    let group = &result.groups[0];
    // 取得価額 100,000 − 特別分配金 20,000 = 80,000 → 単価 800 円 × 50 = 40,000 円。
    assert_eq!(group.acquisition_cost, Yen::new(40_000));
    assert_eq!(group.gain, Yen::new(20_000));
    assert_eq!(group.acquisition_cost_remaining, Yen::new(40_000));
    assert_eq!(group.remaining_quantity, 50);
}

#[test]
fn special_return_floors_remaining_cost_at_zero_and_ignores_later_years() {
    let accounts = [account(1, AccountKind::General)];
    let instruments = [jpy_instrument(10, InstrumentKind::MutualFund)];
    let transactions = [jpy_tx(
        1,
        1,
        10,
        TransactionKind::Buy,
        "2026-01-10",
        10,
        50_000,
        0,
        0,
    )];
    let income = [
        jpy_special_return(1, 1, 10, "2026-03-10", 80_000),
        jpy_special_return(2, 1, 10, "2027-03-10", 10_000),
    ];
    let form = DisposalTaxInput {
        tax_year: year(2026),
        accounts: &accounts,
        instruments: &instruments,
        transactions: &transactions,
        rsu_vests: &[],
        income: &income,
        reporting: &[],
    };
    let result = calculate_disposal_tax(&form).unwrap();
    assert_eq!(result.groups[0].acquisition_cost_remaining, Yen::ZERO);
    assert!(
        result.assumptions[0].contains("1 件"),
        "{:?}",
        result.assumptions
    );
}
