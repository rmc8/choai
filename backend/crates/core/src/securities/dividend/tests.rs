use super::*;
use crate::securities::{InstrumentKind, TransactionKind};
use crate::{Currency, FxAmount, IsoDate};

fn date(value: &str) -> IsoDate {
    IsoDate::new(value).unwrap()
}

fn year(value: i32) -> TaxYear {
    TaxYear::new(value).unwrap()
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

fn income(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    kind: IncomeKind,
    paid_on: &str,
    gross: i64,
    withholding: i64,
) -> SecuritiesIncome {
    SecuritiesIncome {
        id,
        account_id,
        instrument_id,
        kind,
        paid_on: date(paid_on),
        gross_amount: FxAmount::new(Currency::Jpy, gross),
        foreign_tax: FxAmount::new(Currency::Jpy, 0),
        fx: None,
        yen_gross_amount: Yen::new(gross),
        yen_foreign_tax: Yen::ZERO,
        withholding_tax: Yen::new(withholding),
        memo: None,
    }
}

fn jpy_tx(
    id: i64,
    account_id: i64,
    instrument_id: i64,
    kind: TransactionKind,
    trade_date: &str,
    quantity: i64,
    gross: i64,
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
        fee: FxAmount::new(Currency::Jpy, 0),
        fx: None,
        yen_gross_amount: Yen::new(gross),
        yen_fee: Yen::ZERO,
        withholding_tax: Yen::ZERO,
        memo: None,
    }
}

struct Case {
    accounts: Vec<SecuritiesAccount>,
    instruments: Vec<SecuritiesInstrument>,
    transactions: Vec<SecuritiesTransaction>,
    income: Vec<SecuritiesIncome>,
    reporting: Vec<(i64, AccountReporting)>,
    dividend_taxation: Vec<DividendTaxationEntry>,
    dividend_method: DividendTaxationMethod,
    carryovers: Vec<CarryoverLoss>,
}

impl Case {
    fn new(accounts: Vec<SecuritiesAccount>, instruments: Vec<SecuritiesInstrument>) -> Self {
        Self {
            accounts,
            instruments,
            transactions: Vec::new(),
            income: Vec::new(),
            reporting: Vec::new(),
            dividend_taxation: Vec::new(),
            dividend_method: DividendTaxationMethod::Separate,
            carryovers: Vec::new(),
        }
    }

    fn run(&self, tax_year: i32) -> Result<ListedSecuritiesTaxResult, SecuritiesError> {
        calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
            tax_year: year(tax_year),
            accounts: &self.accounts,
            instruments: &self.instruments,
            transactions: &self.transactions,
            rsu_vests: &[],
            income: &self.income,
            reporting: &self.reporting,
            dividend_taxation: &self.dividend_taxation,
            dividend_method: self.dividend_method,
            carryover_losses: &self.carryovers,
        })
    }
}

#[test]
fn classifies_separate_omitted_nisa_and_special_return() {
    let mut case = Case::new(
        vec![
            account(1, AccountKind::SpecifiedWithholding),
            account(2, AccountKind::SpecifiedWithholding),
            account(3, AccountKind::Nisa),
        ],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.income = vec![
        // 1: 申告分離（源泉あり・配当）
        income(
            1,
            1,
            10,
            IncomeKind::Dividend,
            "2026-03-10",
            100_000,
            15_315,
        ),
        // 2: 申告不要（源泉あり・配当）
        income(2, 2, 10, IncomeKind::Dividend, "2026-03-10", 50_000, 7_657),
        // 3: NISA（非課税）
        income(3, 3, 10, IncomeKind::Dividend, "2026-03-10", 30_000, 0),
        // 4: 元本払戻金（非課税）
        income(4, 1, 10, IncomeKind::SpecialReturn, "2026-04-10", 10_000, 0),
    ];
    case.dividend_taxation = vec![DividendTaxationEntry {
        account_id: 2,
        taxation: DividendTaxation::Omit,
    }];
    let result = case.run(2026).unwrap();
    assert_eq!(result.dividends.separate_dividend_income, Yen::new(100_000));
    assert_eq!(result.dividends.omitted_income, Yen::new(50_000));
    assert_eq!(result.dividends.nisa_income, Yen::new(30_000));
    assert_eq!(result.dividends.special_returns, Yen::new(10_000));
    assert_eq!(result.dividends.withholding_tax, Yen::new(15_315));
    assert_eq!(result.withholding_tax, Yen::new(15_315));
    assert_eq!(result.dividends.groups.len(), 4);
    // 1,000 円未満切捨て → 100,000 × 15% = 15,000、復興 15,000 × 2.1% = 315。
    assert_eq!(result.taxable_base, Yen::new(100_000));
    assert_eq!(result.income_tax, Yen::new(15_000));
    assert_eq!(result.reconstruction_tax, Yen::new(315));
    assert_eq!(result.total_tax, Yen::new(15_300));
    // 源泉徴収税額 15,315 が税額 15,300 を上回る差 15 円は還付（そのまま）。
    assert_eq!(result.filing_tax, Yen::new(-15));
}

#[test]
fn interest_is_separate_and_taxed_with_dividends() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![
            jpy_instrument(10, InstrumentKind::Mmf),
            jpy_instrument(11, InstrumentKind::ListedStock),
        ],
    );
    case.income = vec![
        income(1, 1, 10, IncomeKind::Interest, "2026-05-10", 40_000, 8_126),
        income(2, 1, 11, IncomeKind::Dividend, "2026-05-10", 60_000, 12_189),
    ];
    let result = case.run(2026).unwrap();
    assert_eq!(result.dividends.separate_interest_income, Yen::new(40_000));
    assert_eq!(result.dividends.separate_dividend_income, Yen::new(60_000));
    assert_eq!(result.dividends.withholding_tax, Yen::new(20_315));
    assert_eq!(result.taxable_base, Yen::new(100_000));
    assert_eq!(result.income_tax, Yen::new(15_000));
    assert_eq!(result.reconstruction_tax, Yen::new(315));
    assert_eq!(result.withholding_tax, Yen::new(20_315));
    // 差引 15,300 − 20,315 = −5,015 → 還付（そのまま）。
    assert_eq!(result.filing_tax, Yen::new(-5_015));
}

#[test]
fn disposal_loss_offsets_separate_dividends_and_carries_remainder() {
    let mut case = Case::new(
        vec![account(1, AccountKind::SpecifiedNoWithholding)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.transactions = vec![
        jpy_tx(1, 1, 10, TransactionKind::Buy, "2026-01-10", 100, 1_000_000),
        jpy_tx(2, 1, 10, TransactionKind::Sell, "2026-02-10", 100, 900_000),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2026-03-10",
        40_000,
        6_126,
    )];
    let result = case.run(2026).unwrap();
    // 譲渡損失 100,000 − 配当 40,000 = 繰越残 60,000。
    assert_eq!(result.disposal.listed_gain, Yen::new(-100_000));
    assert_eq!(
        result.disposal_loss_used_against_dividends,
        Yen::new(40_000)
    );
    assert_eq!(result.dividend_income_after, Yen::ZERO);
    assert_eq!(result.listed_gain_after, Yen::ZERO);
    assert_eq!(
        result.carryover_out,
        vec![CarryoverLoss {
            year: year(2026),
            amount: Yen::new(60_000),
        }]
    );
    assert_eq!(result.taxable_base, Yen::ZERO);
    assert_eq!(result.total_tax, Yen::ZERO);
    assert_eq!(result.filing_tax, Yen::new(-6_126));
    assert_eq!(result.carryover_used, Vec::<CarryoverUsed>::new());
}

#[test]
fn omitted_and_nisa_dividends_do_not_offset_loss() {
    let mut case = Case::new(
        vec![
            account(1, AccountKind::SpecifiedWithholding),
            account(2, AccountKind::Nisa),
        ],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.transactions = vec![
        jpy_tx(1, 1, 10, TransactionKind::Buy, "2026-01-10", 100, 1_000_000),
        jpy_tx(
            2,
            1,
            10,
            TransactionKind::Sell,
            "2026-02-10",
            100,
            1_200_000,
        ),
    ];
    case.income = vec![
        income(1, 2, 10, IncomeKind::Dividend, "2026-03-10", 50_000, 0),
        income(2, 1, 10, IncomeKind::Dividend, "2026-03-10", 20_000, 3_063),
    ];
    case.dividend_taxation = vec![
        DividendTaxationEntry {
            account_id: 1,
            taxation: DividendTaxation::Omit,
        },
        DividendTaxationEntry {
            account_id: 2,
            taxation: DividendTaxation::Omit,
        },
    ];
    let result = case.run(2026).unwrap();
    // NISA・申告不要は通算対象外。譲渡益 200,000 のみ課税。
    assert_eq!(result.disposal_loss_used_against_dividends, Yen::ZERO);
    assert_eq!(result.dividends.separate_dividend_income, Yen::ZERO);
    assert_eq!(result.listed_gain_after, Yen::new(200_000));
    assert_eq!(result.taxable_base, Yen::new(200_000));
    assert_eq!(result.income_tax, Yen::new(30_000));
    assert_eq!(result.reconstruction_tax, Yen::new(630));
    assert_eq!(result.withholding_tax, Yen::ZERO);
    assert_eq!(result.filing_tax, Yen::new(30_600));
}

#[test]
fn carryover_is_applied_to_gain_first_then_dividends_and_expires_after_three_years() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.transactions = vec![
        jpy_tx(1, 1, 10, TransactionKind::Buy, "2026-01-10", 100, 1_000_000),
        jpy_tx(2, 1, 10, TransactionKind::Sell, "2026-02-10", 50, 600_000),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2026-03-10",
        80_000,
        12_252,
    )];
    case.carryovers = vec![
        CarryoverLoss {
            year: year(2023),
            amount: Yen::new(150_000),
        },
        CarryoverLoss {
            year: year(2024),
            amount: Yen::new(100_000),
        },
    ];
    let result = case.run(2026).unwrap();
    // 譲渡益 100,000 を 2023 年損失 150,000 からまず控除 → 残 50,000 を配当 80,000 から控除 →
    // 配当残 30,000、2023 年残 0。2024 年損失 100,000 は配当残 30,000 を控除 → 翌年へ 70,000。
    assert_eq!(result.listed_gain_after, Yen::ZERO);
    assert_eq!(result.dividend_income_after, Yen::ZERO);
    assert_eq!(
        result.carryover_used,
        vec![
            CarryoverUsed {
                year: year(2023),
                amount: Yen::new(150_000),
            },
            CarryoverUsed {
                year: year(2024),
                amount: Yen::new(30_000),
            },
        ]
    );
    assert_eq!(
        result.carryover_out,
        vec![CarryoverLoss {
            year: year(2024),
            amount: Yen::new(70_000),
        }]
    );
    assert_eq!(result.taxable_base, Yen::ZERO);
}

#[test]
fn carryover_older_than_three_years_is_rejected() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.carryovers = vec![CarryoverLoss {
        year: year(2022),
        amount: Yen::new(10_000),
    }];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::CarryoverOutOfRange {
            year: 2022,
            tax_year: 2026,
        }
    );
}

#[test]
fn carryover_validation_errors() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.carryovers = vec![
        CarryoverLoss {
            year: year(2025),
            amount: Yen::new(10_000),
        },
        CarryoverLoss {
            year: year(2025),
            amount: Yen::new(20_000),
        },
    ];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::DuplicateCarryover(2025)
    );
    case.carryovers = vec![CarryoverLoss {
        year: year(2025),
        amount: Yen::ZERO,
    }];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::NonPositiveCarryoverAmount {
            year: 2025,
            amount: 0,
        }
    );
    case.carryovers = vec![CarryoverLoss {
        year: year(2026),
        amount: Yen::new(10_000),
    }];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::CarryoverOutOfRange {
            year: 2026,
            tax_year: 2026,
        }
    );
}

#[test]
fn dividend_taxation_and_tax_rounding_edge_cases() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    // 1,999 円は 1,000 円未満切捨て → 課税標準 1,000、所得税 150、復興 3（150×2.1%=3.15→3）、合計 100 円未満切捨て 100。
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2026-03-10",
        1_999,
        0,
    )];
    let result = case.run(2026).unwrap();
    assert_eq!(result.taxable_base, Yen::new(1_000));
    assert_eq!(result.income_tax, Yen::new(150));
    assert_eq!(result.reconstruction_tax, Yen::new(3));
    assert_eq!(result.total_tax, Yen::new(100));
    assert_eq!(result.filing_tax, Yen::new(100));

    // 課税方法の重複・未知口座。
    case.dividend_taxation = vec![
        DividendTaxationEntry {
            account_id: 1,
            taxation: DividendTaxation::Separate,
        },
        DividendTaxationEntry {
            account_id: 1,
            taxation: DividendTaxation::Omit,
        },
    ];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::DuplicateDividendTaxation { account_id: 1 }
    );
    case.dividend_taxation = vec![DividendTaxationEntry {
        account_id: 99,
        taxation: DividendTaxation::Separate,
    }];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::UnknownAccount { account_id: 99 }
    );
}

#[test]
fn omitted_dividend_is_rejected_when_specified_withholding_has_reported_loss() {
    let mut case = Case::new(
        vec![account(1, AccountKind::SpecifiedWithholding)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.transactions = vec![
        jpy_tx(1, 1, 10, TransactionKind::Buy, "2026-01-10", 100, 1_000_000),
        jpy_tx(2, 1, 10, TransactionKind::Sell, "2026-02-10", 100, 900_000),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::Dividend,
        "2026-03-10",
        10_000,
        1_531,
    )];
    case.dividend_taxation = vec![DividendTaxationEntry {
        account_id: 1,
        taxation: DividendTaxation::Omit,
    }];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::OmitNotAllowedWithReportedLoss { account_id: 1 }
    );

    // 申告分離なら通算できる。
    case.dividend_taxation = vec![DividendTaxationEntry {
        account_id: 1,
        taxation: DividendTaxation::Separate,
    }];
    let result = case.run(2026).unwrap();
    assert_eq!(
        result.disposal_loss_used_against_dividends,
        Yen::new(10_000)
    );
    assert_eq!(
        result.carryover_out,
        vec![CarryoverLoss {
            year: year(2026),
            amount: Yen::new(90_000),
        }]
    );
}

#[test]
fn special_return_in_income_does_not_enter_tax_but_reduces_cost() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::MutualFund)],
    );
    case.transactions = vec![
        jpy_tx(1, 1, 10, TransactionKind::Buy, "2026-01-10", 100, 100_000),
        jpy_tx(2, 1, 10, TransactionKind::Sell, "2026-06-10", 50, 60_000),
    ];
    case.income = vec![income(
        1,
        1,
        10,
        IncomeKind::SpecialReturn,
        "2026-03-10",
        20_000,
        0,
    )];
    let result = case.run(2026).unwrap();
    assert_eq!(result.dividends.special_returns, Yen::new(20_000));
    assert_eq!(result.dividends.separate_dividend_income, Yen::ZERO);
    // 取得費 100,000 − 20,000 = 80,000 → 50 株分 40,000、譲渡益 20,000。
    assert_eq!(result.disposal.listed_gain, Yen::new(20_000));
    assert_eq!(result.taxable_base, Yen::new(20_000));
    assert_eq!(result.filing_tax, Yen::new(3_000));
    assert_eq!(result.sources.len(), 7);
    assert!(result.sources.iter().all(|s| s.checked == "2026-12-25"));
    assert_eq!(result.disclaimer, DISCLAIMER);
    assert_ne!(result.assumptions.len(), 9);
}

#[test]
fn income_out_of_year_is_ignored_and_future_ones_are_counted() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.income = vec![
        income(1, 1, 10, IncomeKind::Dividend, "2025-03-10", 10_000, 1_531),
        income(2, 1, 10, IncomeKind::Dividend, "2026-03-10", 20_000, 3_063),
        income(3, 1, 10, IncomeKind::Dividend, "2027-03-10", 30_000, 4_594),
    ];
    let result = case.run(2026).unwrap();
    assert_eq!(result.dividends.separate_dividend_income, Yen::new(20_000));
    assert_eq!(result.dividends.withholding_tax, Yen::new(3_063));
    assert_eq!(result.dividends.groups.len(), 1);
    assert_eq!(result.dividends.groups[0].gross_amount, Yen::new(20_000));
    assert!(
        result
            .assumptions
            .iter()
            .any(|line| line.contains("年分外の収益 1 件")),
        "{:?}",
        result.assumptions
    );
}

#[test]
fn income_with_unknown_account_or_instrument_is_rejected() {
    let mut case = Case::new(
        vec![account(1, AccountKind::General)],
        vec![jpy_instrument(10, InstrumentKind::ListedStock)],
    );
    case.income = vec![income(
        1,
        99,
        10,
        IncomeKind::Dividend,
        "2026-03-10",
        10_000,
        0,
    )];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::UnknownAccount { account_id: 99 }
    );

    case.income = vec![income(
        1,
        1,
        99,
        IncomeKind::Dividend,
        "2026-03-10",
        10_000,
        0,
    )];
    assert_eq!(
        case.run(2026).unwrap_err(),
        SecuritiesError::UnknownInstrument { instrument_id: 99 }
    );
}

#[test]
fn general_method_routes_reported_dividends_to_general_and_keeps_interest_separate() {
    let mut case = Case::new(
        vec![account(1, AccountKind::SpecifiedWithholding)],
        vec![
            jpy_instrument(10, InstrumentKind::ListedStock),
            jpy_instrument(11, InstrumentKind::MutualFund),
        ],
    );
    case.income = vec![
        income(
            1,
            1,
            10,
            IncomeKind::Dividend,
            "2026-03-10",
            1_000_000,
            203_150,
        ),
        income(
            2,
            1,
            11,
            IncomeKind::FundDistribution,
            "2026-04-10",
            500_000,
            101_575,
        ),
    ];
    case.dividend_method = DividendTaxationMethod::General;
    let result = case.run(2026).unwrap();
    assert_eq!(
        result.dividends.general_stock_dividends,
        Yen::new(1_000_000)
    );
    assert_eq!(
        result.dividends.general_fund_distributions,
        Yen::new(500_000)
    );
    assert_eq!(
        result.dividends.general_dividend_income,
        Yen::new(1_500_000)
    );
    assert_eq!(result.dividends.separate_dividend_income, Yen::ZERO);
    assert_eq!(result.dividends.separate_interest_income, Yen::ZERO);
    assert!(result.dividends.groups.iter().all(|group| group.general));
    // 2b の暫定税額は分離課税分のみ（総合課税分は接続計算で税額を出す）。
    assert_eq!(result.taxable_base, Yen::ZERO);

    let summary = result.to_tax_summary();
    assert_eq!(summary.tax_year, year(2026));
    assert_eq!(
        summary.general_dividends.domestic_stock,
        Yen::new(1_000_000)
    );
    assert_eq!(
        summary.general_dividends.fund_distribution,
        Yen::new(500_000)
    );
    assert_eq!(summary.reported_withholding_tax, Yen::new(304_725));
    assert_eq!(summary.separate_listed_gain_before, Yen::ZERO);
}

#[test]
fn general_method_does_not_apply_to_omitted_or_nisa_or_interest() {
    let mut case = Case::new(
        vec![
            account(1, AccountKind::SpecifiedWithholding),
            account(2, AccountKind::Nisa),
            account(3, AccountKind::General),
        ],
        vec![
            jpy_instrument(10, InstrumentKind::ListedStock),
            jpy_instrument(11, InstrumentKind::Mmf),
        ],
    );
    case.dividend_taxation = vec![DividendTaxationEntry {
        account_id: 1,
        taxation: DividendTaxation::Omit,
    }];
    case.income = vec![
        income(1, 1, 10, IncomeKind::Dividend, "2026-03-10", 200_000, 0),
        income(2, 2, 10, IncomeKind::Dividend, "2026-03-11", 300_000, 0),
        income(
            3,
            3,
            11,
            IncomeKind::Interest,
            "2026-03-12",
            100_000,
            15_315,
        ),
    ];
    case.dividend_method = DividendTaxationMethod::General;
    let result = case.run(2026).unwrap();
    assert_eq!(result.dividends.general_dividend_income, Yen::ZERO);
    assert_eq!(result.dividends.omitted_income, Yen::new(200_000));
    assert_eq!(result.dividends.nisa_income, Yen::new(300_000));
    // 利子所得は総合課税を選択できないため申告分離のまま。
    assert_eq!(result.dividends.separate_interest_income, Yen::new(100_000));
    assert_eq!(result.dividends.general_dividend_income, Yen::ZERO);
}
