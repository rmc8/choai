//! Property tests for `choai-core`.

use choai_core::ledger::assets::{
    AssetClass, DepreciationMethod, ExpensePolicy, FixedAsset, depreciation_schedule,
};
use choai_core::tax::{
    BlueDeduction, IncomeTaxInput, LifeInsurancePaid, MedicalExpenseInput, MedicalMethod, TaxRules,
    calculate_income_tax,
};
use choai_core::{
    Account, AccountCategory, Currency, ExchangeRate, FiscalYear, FiscalYearStatus, FxAmount,
    IsoDate, Journal, JournalLine, KernelError, NewJournal, Side, TaxCategory, TaxYear, Yen,
    balance_sheet, ceil_to, compute_content_hash, floor_to, mul_div_ceil, mul_div_floor,
    trial_balance, verify_records,
};
use proptest::prelude::*;

fn units() -> impl Strategy<Value = i64> {
    prop::sample::select(vec![1_i64, 10, 100, 1_000])
}

fn currencies() -> impl Strategy<Value = Currency> {
    prop::sample::select(vec![Currency::Jpy, Currency::Usd])
}

proptest! {
    #[test]
    fn floor_to_returns_greatest_multiple_not_above(amount in any::<i64>(), unit in units()) {
        let unit_i128 = i128::from(unit);
        let expected = i128::from(amount) - i128::from(amount).rem_euclid(unit_i128);
        match floor_to(Yen::new(amount), unit) {
            Ok(floored) => {
                prop_assert_eq!(i128::from(floored.as_i64()), expected);
                prop_assert!(i128::from(floored.as_i64()) <= i128::from(amount));
                prop_assert!(i128::from(amount) < i128::from(floored.as_i64()) + unit_i128);
            }
            Err(KernelError::Overflow) => {
                prop_assert!(expected < i128::from(i64::MIN));
            }
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn ceil_to_returns_least_multiple_not_below(amount in any::<i64>(), unit in units()) {
        let unit_i128 = i128::from(unit);
        let a = i128::from(amount);
        let remainder = a.rem_euclid(unit_i128);
        let expected = if remainder == 0 { a } else { a + (unit_i128 - remainder) };
        match ceil_to(Yen::new(amount), unit) {
            Ok(ceiled) => {
                prop_assert_eq!(i128::from(ceiled.as_i64()), expected);
                prop_assert!(i128::from(ceiled.as_i64()) >= a);
                prop_assert!(a > i128::from(ceiled.as_i64()) - unit_i128);
            }
            Err(KernelError::Overflow) => {
                prop_assert!(expected > i128::from(i64::MAX));
            }
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn mul_div_floor_matches_exact_integer_division(
        amount in any::<i64>(),
        numerator in any::<i64>(),
        denominator in 1_i64..=i64::MAX,
    ) {
        let product = i128::from(amount) * i128::from(numerator);
        let expected = product.div_euclid(i128::from(denominator));
        match mul_div_floor(Yen::new(amount), numerator, denominator) {
            Ok(result) => prop_assert_eq!(i128::from(result.as_i64()), expected),
            Err(KernelError::Overflow) => prop_assert!(
                expected < i128::from(i64::MIN) || expected > i128::from(i64::MAX)
            ),
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn mul_div_ceil_matches_exact_integer_division(
        amount in any::<i64>(),
        numerator in any::<i64>(),
        denominator in 1_i64..=i64::MAX,
    ) {
        let product = i128::from(amount) * i128::from(numerator);
        let denominator_i128 = i128::from(denominator);
        let quotient = product.div_euclid(denominator_i128);
        let expected = if product.rem_euclid(denominator_i128) == 0 {
            quotient
        } else {
            quotient + 1
        };
        match mul_div_ceil(Yen::new(amount), numerator, denominator) {
            Ok(result) => prop_assert_eq!(i128::from(result.as_i64()), expected),
            Err(KernelError::Overflow) => prop_assert!(
                expected < i128::from(i64::MIN) || expected > i128::from(i64::MAX)
            ),
            Err(other) => prop_assert!(false, "unexpected error: {other:?}"),
        }
    }

    #[test]
    fn yen_serde_roundtrips_as_integer(amount in any::<i64>()) {
        let yen = Yen::new(amount);
        let json = serde_json::to_string(&yen).unwrap();
        let back: Yen = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(back, yen);
        prop_assert_eq!(json, amount.to_string());
    }

    #[test]
    fn fx_amount_serde_roundtrips(currency in currencies(), minor_units in any::<i64>()) {
        let amount = FxAmount::new(currency, minor_units);
        let json = serde_json::to_string(&amount).unwrap();
        let back: FxAmount = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(back, amount);
    }

    #[test]
    fn tax_year_serde_roundtrips(year in 1_i32..=9_999) {
        let tax_year = TaxYear::new(year).unwrap();
        let json = serde_json::to_string(&tax_year).unwrap();
        let back: TaxYear = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(back, tax_year);
    }

    #[test]
    fn exchange_rate_floor_and_ceil_differ_by_at_most_one(
        minor_units in -1_000_000_000_i64..=1_000_000_000_i64,
    ) {
        let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
        let amount = FxAmount::new(Currency::Usd, minor_units);
        let floor = rate.convert_floor(amount).unwrap();
        let ceil = rate.convert_ceil(amount).unwrap();
        prop_assert!(floor.minor_units() <= ceil.minor_units());
        prop_assert!(ceil.minor_units() - floor.minor_units() <= 1);
    }

    #[test]
    fn balanced_ledger_satisfies_reports_and_verify(
        amount in 1_i64..=1_000_000_000_i64,
        day in 1_u32..=28,
    ) {
        let date = IsoDate::new(&format!("2025-03-{day:02}")).unwrap();
        let lines = vec![
            JournalLine {
                side: Side::Debit,
                account_code: "1001".to_owned(),
                amount: Yen::new(amount),
                tax_category: TaxCategory::OutOfScope,
            },
            JournalLine {
                side: Side::Credit,
                account_code: "4001".to_owned(),
                amount: Yen::new(amount),
                tax_category: TaxCategory::TaxableSale10,
            },
        ];
        let new = NewJournal {
            date: date.clone(),
            description: "売上".to_owned(),
            counterparty: None,
            source: "test".to_owned(),
            lines: lines.clone(),
        };
        let journal = Journal {
            id: 1,
            fiscal_year: TaxYear::new(2025).unwrap(),
            date,
            description: "売上".to_owned(),
            counterparty: None,
            source: "test".to_owned(),
            content_hash: compute_content_hash(&new),
            lines,
        };
        let accounts = vec![
            Account::new("1001", "現金", AccountCategory::Asset).unwrap(),
            Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
        ];
        let fiscal_years = vec![FiscalYear::new(
            TaxYear::new(2025).unwrap(),
            FiscalYearStatus::Open,
        )];
        let tb = trial_balance(&accounts, &[], std::slice::from_ref(&journal)).unwrap();
        prop_assert!(tb.is_balanced());
        let bs = balance_sheet(&accounts, &[], std::slice::from_ref(&journal)).unwrap();
        prop_assert_eq!(bs.total_assets, bs.total_liabilities_and_equity);
        let issues = verify_records(&accounts, &fiscal_years, &[], &[journal]);
        prop_assert!(issues.is_empty(), "{issues:?}");
    }
    #[test]
    fn depreciation_schedule_reaches_one_yen_monotonically(
        cost in 2_i64..=1_000_000_000_i64,
        useful_life in 2_u16..=50,
        method in prop::sample::select(vec![
            DepreciationMethod::StraightLine,
            DepreciationMethod::DecliningBalance,
        ]),
        month in 1_u8..=12,
    ) {
        let service_date = IsoDate::new(&format!("2025-{month:02}-15")).unwrap();
        let asset = FixedAsset {
            id: 1,
            name: "property".to_owned(),
            class: AssetClass::ToolsFixtures,
            acquisition_date: service_date.clone(),
            service_start_date: service_date,
            acquisition_cost: Yen::new(cost),
            useful_life_years: Some(useful_life),
            method: Some(method),
            policy: ExpensePolicy::Depreciable,
            is_short_life: false,
            is_for_leasing: false,
            asset_account_code: "1001".to_owned(),
            accumulated_depreciation_account_code: Some("1002".to_owned()),
            depreciation_expense_account_code: "5001".to_owned(),
        };
        let schedule = depreciation_schedule(&asset, TaxYear::new(2075).unwrap()).unwrap();
        prop_assert!(!schedule.is_empty());
        let mut opening = Yen::new(cost);
        for entry in &schedule {
            prop_assert_eq!(entry.opening_book_value, opening);
            prop_assert!(entry.depreciation.as_i64() > 0);
            prop_assert_eq!(
                entry.opening_book_value.checked_sub(entry.depreciation).unwrap(),
                entry.closing_book_value
            );
            prop_assert!(entry.closing_book_value.as_i64() >= 1);
            prop_assert!(entry.closing_book_value < entry.opening_book_value);
            prop_assert!((1..=12).contains(&entry.months_used));
            opening = entry.closing_book_value;
        }
        prop_assert_eq!(schedule.last().unwrap().closing_book_value, Yen::new(1));
    }

    #[test]
    fn income_tax_result_is_rounded_and_non_negative(
        year in prop::sample::select(vec![2025_i32, 2026]),
        salary_revenue in 0_i64..=50_000_000,
        income_adjustment_eligible in any::<bool>(),
        business_revenue in 0_i64..=50_000_000,
        business_expenses in 0_i64..=50_000_000,
        blue_deduction in prop::sample::select(vec![
            BlueDeduction::None,
            BlueDeduction::TenMan,
            BlueDeduction::FiftyFiveMan,
            BlueDeduction::SixtyFiveMan,
        ]),
        misc_income in 0_i64..=20_000_000,
        social_insurance in 0_i64..=5_000_000,
        small_business_mutual_aid in 0_i64..=2_000_000,
        life_general_new in 0_i64..=200_000,
        life_general_old in 0_i64..=200_000,
        life_medical_care in 0_i64..=200_000,
        life_pension_new in 0_i64..=200_000,
        life_pension_old in 0_i64..=200_000,
        dependent_under_23 in any::<bool>(),
        earthquake_insurance in 0_i64..=100_000,
        old_long_term_insurance in 0_i64..=100_000,
        medical_expenses in 0_i64..=5_000_000,
        reimbursed in 0_i64..=5_000_000,
        self_medication_expenses in 0_i64..=500_000,
        self_medication_eligible in any::<bool>(),
        method in prop::sample::select(vec![
            MedicalMethod::Auto,
            MedicalMethod::Normal,
            MedicalMethod::SelfMedication,
        ]),
        donations in 0_i64..=5_000_000,
        other_deductions in 0_i64..=10_000_000,
        withholding_tax in 0_i64..=20_000_000,
    ) {
        let input = IncomeTaxInput {
            tax_year: TaxYear::new(year).unwrap(),
            salary_revenue: Yen::new(salary_revenue),
            income_adjustment_eligible,
            business_revenue: Yen::new(business_revenue),
            business_expenses: Yen::new(business_expenses),
            blue_deduction,
            misc_income: Yen::new(misc_income),
            social_insurance: Yen::new(social_insurance),
            small_business_mutual_aid: Yen::new(small_business_mutual_aid),
            life_insurance: LifeInsurancePaid {
                general_new: Yen::new(life_general_new),
                general_old: Yen::new(life_general_old),
                medical_care: Yen::new(life_medical_care),
                pension_new: Yen::new(life_pension_new),
                pension_old: Yen::new(life_pension_old),
            },
            dependent_under_23,
            earthquake_insurance: Yen::new(earthquake_insurance),
            old_long_term_insurance: Yen::new(old_long_term_insurance),
            medical: MedicalExpenseInput {
                expenses: Yen::new(medical_expenses),
                reimbursed: Yen::new(reimbursed),
                self_medication_expenses: Yen::new(self_medication_expenses),
                self_medication_eligible,
                method,
            },
            donations: Yen::new(donations),
            other_deductions: Yen::new(other_deductions),
            withholding_tax: Yen::new(withholding_tax),
        };
        let result = calculate_income_tax(&input).unwrap();
        prop_assert_eq!(result.taxable_income.as_i64() % 1_000, 0);
        prop_assert_eq!(result.total_tax.as_i64() % 100, 0);
        prop_assert!(result.base_income_tax.as_i64() >= 0);
        prop_assert!(result.reconstruction_tax.as_i64() >= 0);
        prop_assert!(result.taxable_income.as_i64() >= 0);
        if result.filing_tax.as_i64() > 0 {
            prop_assert_eq!(result.filing_tax.as_i64() % 100, 0);
        }
        prop_assert!(!result.sources.is_empty());
        prop_assert!(!result.assumptions.is_empty());
        prop_assert!(!result.disclaimer.is_empty());
    }

    #[test]
    fn increasing_other_deductions_does_not_increase_taxable_income(
        year in prop::sample::select(vec![2025_i32, 2026]),
        misc_income in 0_i64..=20_000_000,
        other_deductions in 0_i64..=10_000_000,
        extra in 0_i64..=1_000_000,
    ) {
        let mut base = IncomeTaxInput {
            tax_year: TaxYear::new(year).unwrap(),
            salary_revenue: Yen::ZERO,
            income_adjustment_eligible: false,
            business_revenue: Yen::ZERO,
            business_expenses: Yen::ZERO,
            blue_deduction: BlueDeduction::None,
            misc_income: Yen::new(misc_income),
            social_insurance: Yen::ZERO,
            small_business_mutual_aid: Yen::ZERO,
            life_insurance: LifeInsurancePaid {
                general_new: Yen::ZERO,
                general_old: Yen::ZERO,
                medical_care: Yen::ZERO,
                pension_new: Yen::ZERO,
                pension_old: Yen::ZERO,
            },
            dependent_under_23: false,
            earthquake_insurance: Yen::ZERO,
            old_long_term_insurance: Yen::ZERO,
            medical: MedicalExpenseInput::zero(),
            donations: Yen::ZERO,
            other_deductions: Yen::new(other_deductions),
            withholding_tax: Yen::ZERO,
        };
        let smaller = calculate_income_tax(&base).unwrap();
        base.other_deductions = Yen::new(other_deductions + extra);
        let larger = calculate_income_tax(&base).unwrap();
        prop_assert!(larger.taxable_income <= smaller.taxable_income);
    }

    #[test]
    fn basic_deduction_is_non_increasing_in_income(
        year in prop::sample::select(vec![2025_i32, 2026]),
        income in 0_i64..=60_000_000,
    ) {
        let rules = TaxRules::for_year(TaxYear::new(year).unwrap()).unwrap();
        let lower = rules.basic_deduction(Yen::new(income));
        let higher = rules.basic_deduction(Yen::new(income + 1_000_000));
        prop_assert!(higher <= lower);
    }

    #[test]
    fn disposal_group_invariants_hold_for_any_trade_sequence(
        events in prop::collection::vec(
            (
                prop::bool::weighted(0.4),
                1_i64..=50,
                100_i64..=1_000_000,
                0_i64..=1_000,
            ),
            1..=8,
        ),
    ) {
        use choai_core::securities::{
            AccountKind, DisposalTaxInput, InstrumentKind, SecuritiesAccount,
            SecuritiesInstrument, SecuritiesTransaction, TransactionKind, calculate_disposal_tax,
        };
        use choai_core::{AccountReporting, Currency, FxAmount};
        let account = SecuritiesAccount {
            id: 1,
            name: "口座".to_owned(),
            broker: "証券会社".to_owned(),
            kind: AccountKind::SpecifiedNoWithholding,
        };
        let instrument = SecuritiesInstrument {
            id: 10,
            symbol: "7203".to_owned(),
            name: "上場株式".to_owned(),
            kind: InstrumentKind::ListedStock,
            currency: Currency::Jpy,
        };
        let transactions: Vec<SecuritiesTransaction> = events
            .iter()
            .enumerate()
            .map(|(i, &(is_buy, quantity, gross, fee))| SecuritiesTransaction {
                id: i64::try_from(i).unwrap_or(0) + 1,
                account_id: 1,
                instrument_id: 10,
                kind: if is_buy {
                    TransactionKind::Buy
                } else {
                    TransactionKind::Sell
                },
                trade_date: IsoDate::new(&format!("2026-01-{:02}", i + 1)).unwrap(),
                contract_date: None,
                quantity,
                price: None,
                gross_amount: FxAmount::new(Currency::Jpy, gross),
                fee: FxAmount::new(Currency::Jpy, fee),
                fx: None,
                yen_gross_amount: Yen::new(gross),
                yen_fee: Yen::new(fee),
                withholding_tax: Yen::ZERO,
                memo: None,
            })
            .collect();
        let tax_year = TaxYear::new(2026).unwrap();
        let result = calculate_disposal_tax(&DisposalTaxInput {
            tax_year,
            accounts: std::slice::from_ref(&account),
            instruments: std::slice::from_ref(&instrument),
            transactions: &transactions,
            rsu_vests: &[],
            income: &[],
            reporting: &[(1, AccountReporting::Report)],
        });
        let Ok(result) = result else {
            return Ok(());
        };
        let group = &result.groups[0];
        prop_assert_eq!(
            group.gain.as_i64(),
            group.proceeds.as_i64()
                - group.acquisition_cost.as_i64()
                - group.transfer_fees.as_i64()
        );
        prop_assert!(group.remaining_quantity >= 0);
        prop_assert!(group.acquisition_cost_remaining.as_i64() >= 0);
        prop_assert_eq!(result.listed_gain, group.gain);
    }

    #[test]
    fn listed_securities_tax_invariants_hold(
        gross in 1_i64..=5_000_000,
        withholding in 0_i64..=1_000_000,
        buy in 1_000_i64..=5_000_000,
        sell in 1_000_i64..=5_000_000,
        quantity in 1_i64..=50,
        carryover_amount in 0_i64..=1_000_000,
    ) {
        use choai_core::securities::{
            AccountKind, AccountReporting, CarryoverLoss, IncomeKind, InstrumentKind,
            ListedSecuritiesTaxInput, SecuritiesAccount, SecuritiesIncome, SecuritiesInstrument,
            SecuritiesTransaction, TransactionKind, calculate_listed_securities_tax,
        };
        use choai_core::{Currency, FxAmount};

        let account = SecuritiesAccount {
            id: 1,
            name: "口座".to_owned(),
            broker: "証券会社".to_owned(),
            kind: AccountKind::SpecifiedWithholding,
        };
        let instrument = SecuritiesInstrument {
            id: 10,
            symbol: "7203".to_owned(),
            name: "上場株式".to_owned(),
            kind: InstrumentKind::ListedStock,
            currency: Currency::Jpy,
        };
        let buy_tx = SecuritiesTransaction {
            id: 1,
            account_id: 1,
            instrument_id: 10,
            kind: TransactionKind::Buy,
            trade_date: IsoDate::new("2026-01-10").unwrap(),
            contract_date: None,
            quantity,
            price: None,
            gross_amount: FxAmount::new(Currency::Jpy, buy),
            fee: FxAmount::new(Currency::Jpy, 0),
            fx: None,
            yen_gross_amount: Yen::new(buy),
            yen_fee: Yen::ZERO,
            withholding_tax: Yen::ZERO,
            memo: None,
        };
        let sell_tx = SecuritiesTransaction {
            id: 2,
            account_id: 1,
            instrument_id: 10,
            kind: TransactionKind::Sell,
            trade_date: IsoDate::new("2026-02-10").unwrap(),
            contract_date: None,
            quantity,
            price: None,
            gross_amount: FxAmount::new(Currency::Jpy, sell),
            fee: FxAmount::new(Currency::Jpy, 0),
            fx: None,
            yen_gross_amount: Yen::new(sell),
            yen_fee: Yen::ZERO,
            withholding_tax: Yen::new(withholding),
            memo: None,
        };
        let dividend = SecuritiesIncome {
            id: 1,
            account_id: 1,
            instrument_id: 10,
            kind: IncomeKind::Dividend,
            paid_on: IsoDate::new("2026-03-10").unwrap(),
            gross_amount: FxAmount::new(Currency::Jpy, gross),
            foreign_tax: FxAmount::new(Currency::Jpy, 0),
            fx: None,
            yen_gross_amount: Yen::new(gross),
            yen_foreign_tax: Yen::ZERO,
            withholding_tax: Yen::new(withholding),
            memo: None,
        };
        let carryovers = if carryover_amount > 0 {
            vec![CarryoverLoss {
                year: TaxYear::new(2025).unwrap(),
                amount: Yen::new(carryover_amount),
            }]
        } else {
            Vec::new()
        };
        let result = calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
            tax_year: TaxYear::new(2026).unwrap(),
            accounts: std::slice::from_ref(&account),
            instruments: std::slice::from_ref(&instrument),
            transactions: &[buy_tx, sell_tx],
            rsu_vests: &[],
            income: std::slice::from_ref(&dividend),
            reporting: &[(1, AccountReporting::Report)],
            dividend_taxation: &[],
            dividend_method: choai_core::securities::DividendTaxationMethod::Separate,
            carryover_losses: &carryovers,
        })
        .unwrap();
        prop_assert!(result.listed_gain_after.as_i64() >= 0);
        prop_assert!(result.dividend_income_after.as_i64() >= 0);
        prop_assert!(result.interest_income_after.as_i64() >= 0);
        prop_assert_eq!(result.taxable_base.as_i64() % 1_000, 0);
        prop_assert!(result.taxable_base.as_i64() >= 0);
        let listed_base = floor_to(result.listed_gain_after, 1_000).unwrap();
        let dividend_base = floor_to(
            result
                .dividend_income_after
                .checked_add(result.interest_income_after)
                .unwrap(),
            1_000,
        )
        .unwrap();
        prop_assert_eq!(
            result.taxable_base,
            listed_base.checked_add(dividend_base).unwrap()
        );
        prop_assert_eq!(
            result.income_tax,
            mul_div_floor(listed_base, 15, 100)
                .unwrap()
                .checked_add(mul_div_floor(dividend_base, 15, 100).unwrap())
                .unwrap()
        );
        prop_assert!(result.income_tax.as_i64() >= 0);
        prop_assert!(result.reconstruction_tax.as_i64() >= 0);
        prop_assert!(result.total_tax.as_i64() >= 0);
        prop_assert_eq!(result.total_tax.as_i64() % 100, 0);
        if result.filing_tax.as_i64() > 0 {
            prop_assert_eq!(result.filing_tax.as_i64() % 100, 0);
        }
        let carryover_years: Vec<i32> = result
            .carryover_out
            .iter()
            .map(|loss| loss.year.year())
            .collect();
        prop_assert!(carryover_years.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(result.carryover_out.iter().all(|loss| loss.amount.as_i64() > 0));
        prop_assert!(!result.assumptions.is_empty());
        prop_assert!(!result.sources.is_empty());
        prop_assert!(!result.disclaimer.is_empty());
    }

}

proptest! {
    #[test]
    fn foreign_tax_credit_invariants(
        income_tax in 0_i64..10_000_000,
        reconstruction in 0_i64..300_000,
        total_income in 1_i64..50_000_000,
        foreign_income in 0_i64..60_000_000,
        foreign_tax in 0_i64..2_000_000,
    ) {
        let input = choai_core::tax::ForeignTaxCreditInput {
            tax_year: TaxYear::new(2026).unwrap(),
            income_tax_before_credit: Yen::new(income_tax),
            reconstruction_tax_before_credit: Yen::new(reconstruction),
            total_income_amount: Yen::new(total_income),
            foreign_income: Yen::new(foreign_income),
            foreign_tax_paid: Yen::new(foreign_tax),
            local_tax_residence: choai_core::tax::LocalTaxResidence::NonDesignatedCity,
            carryovers: &[],
        };
        let result = choai_core::tax::calculate_foreign_tax_credit(&input).unwrap();
        prop_assert!(result.adjusted_foreign_income.as_i64() <= total_income);
        prop_assert!(result.income_tax_limit.as_i64() <= income_tax);
        prop_assert!(result.reconstruction_tax_limit.as_i64() <= reconstruction);
        prop_assert_eq!(
            result.local_tax_limit.as_i64(),
            result.prefectural_tax_limit.as_i64() + result.municipal_tax_limit.as_i64()
        );
        prop_assert!(result.income_tax_credit.as_i64() <= result.income_tax_limit.as_i64());
        prop_assert!(
            result.reconstruction_tax_credit.as_i64()
                <= result.reconstruction_tax_limit.as_i64()
        );
        prop_assert!(result.prefectural_tax_credit.as_i64() <= result.prefectural_tax_limit.as_i64());
        prop_assert!(result.municipal_tax_credit.as_i64() <= result.municipal_tax_limit.as_i64());
        let primary = result.income_tax_credit.as_i64()
            + result.reconstruction_tax_credit.as_i64()
            + result.prefectural_tax_credit.as_i64()
            + result.municipal_tax_credit.as_i64();
        prop_assert!(primary <= foreign_tax);
        prop_assert_eq!(primary + result.excess_current_year.as_i64(), foreign_tax);
        let years: Vec<i32> = result.carryover_out.iter().map(|row| row.year.year()).collect();
        prop_assert!(years.windows(2).all(|pair| pair[0] < pair[1]));
        prop_assert!(result.carryover_out.iter().all(|row| !row.is_zero()));
        prop_assert!(result.income_margin_current_year.as_i64() >= 0);
        prop_assert!(result.prefectural_margin_current_year.as_i64() >= 0);
        prop_assert!(result.municipal_margin_current_year.as_i64() >= 0);
    }

    #[test]
    fn foreign_tax_carryover_never_exceeds_sources(
        excess in 0_i64..500_000,
        income_margin in 0_i64..500_000,
        local_margin in 0_i64..200_000,
        foreign_tax in 0_i64..1_500_000,
        income_tax in 0_i64..3_000_000,
    ) {
        let prior = choai_core::tax::ForeignTaxCarryover {
            year: TaxYear::new(2025).unwrap(),
            excess: Yen::new(excess),
            income_margin: Yen::new(income_margin),
            prefectural_margin: Yen::new(local_margin),
            municipal_margin: Yen::new(local_margin),
        };
        let input = choai_core::tax::ForeignTaxCreditInput {
            tax_year: TaxYear::new(2026).unwrap(),
            income_tax_before_credit: Yen::new(income_tax),
            reconstruction_tax_before_credit: Yen::new(income_tax / 50),
            total_income_amount: Yen::new(5_000_000),
            foreign_income: Yen::new(5_000_000),
            foreign_tax_paid: Yen::new(foreign_tax),
            local_tax_residence: choai_core::tax::LocalTaxResidence::NonDesignatedCity,
            carryovers: std::slice::from_ref(&prior),
        };
        let result = choai_core::tax::calculate_foreign_tax_credit(&input).unwrap();
        prop_assert!(result.carried_income_tax_credit.as_i64() <= income_margin + excess);
        prop_assert!(
            result.carried_prefectural_tax_credit.as_i64()
                + result.carried_municipal_tax_credit.as_i64()
                <= local_margin * 2 + excess
        );
        prop_assert!(result.excess_current_year.as_i64() >= 0);
        prop_assert!(result.carryover_out.iter().all(|row| !row.is_zero()));
    }
}
