//! 居住者に係る外国税額控除（所得税法 95 条・所令 222 条・国税庁 No.1240）。
//!
//! 所得税・復興特別所得税・地方税（道府県民税・市町村民税）の控除限度額、
//! 所得税 → 復興特別所得税 → 地方税の充当順、控除限度超過額と控除余裕額の
//! 3 年繰越（最も古い年から、同一年内は所得税 → 道府県 → 市町村）を計算する。
//! 個人住民税の所得割額そのものは計算しない。

use std::collections::BTreeMap;

use crate::{KernelError, SourceRef, TaxYear, Yen, mul_div_floor};

use crate::tax::TaxError;
use crate::tax::rules::TaxRules;
use crate::tax::types::{
    CarryoverUsed, ForeignTaxCarryover, ForeignTaxCreditInput, ForeignTaxCreditResult,
};

/// 計算結果に付ける固定の免責文言。
const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。確定申告前に最新の法令・公表資料と照合してください。";

static SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "国税庁 No.1240 居住者に係る外国税額控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1240.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 令和8年分 外国税額控除を受けられる方へ（居住者用）",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/tebiki/2026/pdf/040.pdf",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "所得税法第95条・所得税法施行令第222条",
        url: "https://laws.e-gov.go.jp/law/340CO0000000096",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税通則法第119条 国税の確定金額の端数計算等",
        url: "https://www.nta.go.jp/law/tsutatsu/kihon/tsusoku/09/01/119.htm",
        checked: "2026-12-25",
    },
];

const ASSUMPTIONS: &[&str] = &[
    "外国税額控除は所得税・復興特別所得税・地方税（道府県民税・市町村民税）の限度額を計算",
    "控除の充当順は所得税 → 復興特別所得税 → 道府県民税 → 市町村民税",
    "控除限度超過額・控除余裕額は前年以前 3 年内を最も古い年から充当（同一年内は所得税 → 道府県 → 市町村）",
    "所得総額は各種繰越控除前、調整国外所得金額は国外所得金額を所得総額で上限",
    "控除限度額は 1 円未満切捨て",
    "個人住民税の所得割額そのものは計算しない",
];

/// 非負の金額を掛けて割り、1 円未満を切り捨てる（`amount * numerator / denominator`）。
fn ratio_floor(amount: Yen, numerator: Yen, denominator: Yen) -> Result<Yen, TaxError> {
    if denominator == Yen::ZERO || numerator == Yen::ZERO || amount == Yen::ZERO {
        return Ok(Yen::ZERO);
    }
    let value = i128::from(amount.as_i64()) * i128::from(numerator.as_i64())
        / i128::from(denominator.as_i64());
    let value = i64::try_from(value).map_err(|_| TaxError::Kernel(KernelError::Overflow))?;
    Ok(Yen::new(value))
}

fn validate_input(input: &ForeignTaxCreditInput<'_>) -> Result<(), TaxError> {
    let fields = [
        ("income_tax_before_credit", input.income_tax_before_credit),
        (
            "reconstruction_tax_before_credit",
            input.reconstruction_tax_before_credit,
        ),
        ("total_income_amount", input.total_income_amount),
        ("foreign_income", input.foreign_income),
        ("foreign_tax_paid", input.foreign_tax_paid),
    ];
    for (field, value) in fields {
        if value < Yen::ZERO {
            return Err(TaxError::NegativeAmount { field, value });
        }
    }
    Ok(())
}

fn validate_carryovers(
    tax_year: TaxYear,
    carryovers: &[ForeignTaxCarryover],
) -> Result<Vec<ForeignTaxCarryover>, TaxError> {
    let mut sorted = Vec::with_capacity(carryovers.len());
    let mut seen = std::collections::BTreeSet::new();
    for row in carryovers {
        let year = row.year.year();
        let fields = [
            ("excess", row.excess),
            ("income_margin", row.income_margin),
            ("prefectural_margin", row.prefectural_margin),
            ("municipal_margin", row.municipal_margin),
        ];
        for (field, value) in fields {
            if value < Yen::ZERO {
                return Err(TaxError::NegativeAmount { field, value });
            }
        }
        if year < tax_year.year() - 3 || year >= tax_year.year() {
            return Err(TaxError::ForeignTaxCarryoverOutOfRange {
                year,
                tax_year: tax_year.year(),
            });
        }
        if !seen.insert(year) {
            return Err(TaxError::ForeignTaxCarryoverDuplicate(year));
        }
        if row.is_zero() {
            return Err(TaxError::ForeignTaxCarryoverEmpty(year));
        }
        sorted.push(row.clone());
    }
    sorted.sort_by_key(|row| row.year.year());
    Ok(sorted)
}

fn take(target: &mut Yen, available: &mut Yen) -> Result<Yen, TaxError> {
    let used = (*target).min(*available);
    *target = target.checked_sub(used)?;
    *available = available.checked_sub(used)?;
    Ok(used)
}

struct Limits {
    adjusted_foreign_income: Yen,
    income_tax_limit: Yen,
    reconstruction_tax_limit: Yen,
    prefectural_tax_limit: Yen,
    municipal_tax_limit: Yen,
    local_tax_limit: Yen,
}

fn compute_limits(input: &ForeignTaxCreditInput<'_>) -> Result<Limits, TaxError> {
    let adjusted_foreign_income = input.foreign_income.min(input.total_income_amount);
    let income_tax_limit = ratio_floor(
        input.income_tax_before_credit,
        adjusted_foreign_income,
        input.total_income_amount,
    )?;
    let reconstruction_tax_limit = ratio_floor(
        input.reconstruction_tax_before_credit,
        adjusted_foreign_income,
        input.total_income_amount,
    )?;
    let prefectural_tax_limit = mul_div_floor(
        income_tax_limit,
        input.local_tax_residence.prefectural_percent(),
        100,
    )?;
    let municipal_tax_limit = mul_div_floor(
        income_tax_limit,
        input.local_tax_residence.municipal_percent(),
        100,
    )?;
    let local_tax_limit = prefectural_tax_limit.checked_add(municipal_tax_limit)?;
    Ok(Limits {
        adjusted_foreign_income,
        income_tax_limit,
        reconstruction_tax_limit,
        prefectural_tax_limit,
        municipal_tax_limit,
        local_tax_limit,
    })
}

struct Credits {
    income: Yen,
    reconstruction: Yen,
    prefectural: Yen,
    municipal: Yen,
    excess: Yen,
    income_margin: Yen,
    prefectural_margin: Yen,
    municipal_margin: Yen,
}

fn allocate_primary(limits: &Limits, foreign_tax_paid: Yen) -> Result<Credits, TaxError> {
    let mut rem = foreign_tax_paid;
    let mut li = limits.income_tax_limit;
    let mut lr = limits.reconstruction_tax_limit;
    let mut lp = limits.prefectural_tax_limit;
    let mut lm = limits.municipal_tax_limit;
    let income = take(&mut rem, &mut li)?;
    let reconstruction = take(&mut rem, &mut lr)?;
    let prefectural = take(&mut rem, &mut lp)?;
    let municipal = take(&mut rem, &mut lm)?;
    Ok(Credits {
        income,
        reconstruction,
        prefectural,
        municipal,
        excess: rem,
        income_margin: li,
        prefectural_margin: lp,
        municipal_margin: lm,
    })
}

fn record_used(
    used_map: &mut BTreeMap<i32, CarryoverUsed>,
    state: &ForeignTaxCarryover,
    income: Yen,
    prefectural: Yen,
    municipal: Yen,
) -> Result<(), TaxError> {
    if income == Yen::ZERO && prefectural == Yen::ZERO && municipal == Yen::ZERO {
        return Ok(());
    }
    let entry = used_map.entry(state.year.year()).or_insert(CarryoverUsed {
        year: state.year,
        income_tax: Yen::ZERO,
        prefectural_tax: Yen::ZERO,
        municipal_tax: Yen::ZERO,
    });
    entry.income_tax = entry.income_tax.checked_add(income)?;
    entry.prefectural_tax = entry.prefectural_tax.checked_add(prefectural)?;
    entry.municipal_tax = entry.municipal_tax.checked_add(municipal)?;
    Ok(())
}

struct CarryoverTotals {
    income: Yen,
    prefectural: Yen,
    municipal: Yen,
    used: BTreeMap<i32, CarryoverUsed>,
}

fn apply_carryovers(
    states: &mut [ForeignTaxCarryover],
    credits: &mut Credits,
) -> Result<CarryoverTotals, TaxError> {
    let mut totals = CarryoverTotals {
        income: Yen::ZERO,
        prefectural: Yen::ZERO,
        municipal: Yen::ZERO,
        used: BTreeMap::new(),
    };
    if credits.excess > Yen::ZERO {
        // 前年以前の控除余裕額を古い年から超過額に充当（所得税 → 道府県 → 市町村）。
        for state in states.iter_mut() {
            let income = take(&mut credits.excess, &mut state.income_margin)?;
            let prefectural = take(&mut credits.excess, &mut state.prefectural_margin)?;
            let municipal = take(&mut credits.excess, &mut state.municipal_margin)?;
            record_used(&mut totals.used, state, income, prefectural, municipal)?;
            totals.income = totals.income.checked_add(income)?;
            totals.prefectural = totals.prefectural.checked_add(prefectural)?;
            totals.municipal = totals.municipal.checked_add(municipal)?;
        }
    } else {
        // 前年以前の控除限度超過額を古い年から当年の余裕額に充当。
        for state in states.iter_mut() {
            let income = take(&mut credits.income_margin, &mut state.excess)?;
            let prefectural = take(&mut credits.prefectural_margin, &mut state.excess)?;
            let municipal = take(&mut credits.municipal_margin, &mut state.excess)?;
            record_used(&mut totals.used, state, income, prefectural, municipal)?;
            totals.income = totals.income.checked_add(income)?;
            totals.prefectural = totals.prefectural.checked_add(prefectural)?;
            totals.municipal = totals.municipal.checked_add(municipal)?;
        }
    }
    Ok(totals)
}

fn build_carryover_out(
    tax_year: TaxYear,
    states: Vec<ForeignTaxCarryover>,
    credits: &Credits,
) -> Vec<ForeignTaxCarryover> {
    // 前年以前は tax_year − 2 年以降のみ（tax_year − 3 は当年が最終使用年）。
    let mut carryover_out: Vec<ForeignTaxCarryover> = states
        .into_iter()
        .filter(|row| row.year.year() >= tax_year.year() - 2 && !row.is_zero())
        .collect();
    let current_row = ForeignTaxCarryover {
        year: tax_year,
        excess: credits.excess,
        income_margin: credits.income_margin,
        prefectural_margin: credits.prefectural_margin,
        municipal_margin: credits.municipal_margin,
    };
    if !current_row.is_zero() {
        carryover_out.push(current_row);
    }
    carryover_out.sort_by_key(|row| row.year.year());
    carryover_out
}

/// 居住者に係る外国税額控除を計算する（No.1240・所令 222 条）。
///
/// # Errors
///
/// - 対応していない年分のとき [`TaxError::UnsupportedTaxYear`]
/// - 入力に負の値があるとき [`TaxError::NegativeAmount`]
/// - 繰越の年分が対象年分の前年以前 3 年内にないとき
///   [`TaxError::ForeignTaxCarryoverOutOfRange`]
/// - 繰越の年分が重複しているとき [`TaxError::ForeignTaxCarryoverDuplicate`]
/// - 繰越が全項目 0 のとき [`TaxError::ForeignTaxCarryoverEmpty`]
/// - 計算が `i64` の範囲を超えたとき [`TaxError::Kernel`]
pub fn calculate_foreign_tax_credit(
    input: &ForeignTaxCreditInput<'_>,
) -> Result<ForeignTaxCreditResult, TaxError> {
    let _ = TaxRules::for_year(input.tax_year)?;
    validate_input(input)?;
    let mut states = validate_carryovers(input.tax_year, input.carryovers)?;
    let limits = compute_limits(input)?;
    let mut credits = allocate_primary(&limits, input.foreign_tax_paid)?;
    let totals = apply_carryovers(&mut states, &mut credits)?;
    let carryover_out = build_carryover_out(input.tax_year, states, &credits);

    Ok(ForeignTaxCreditResult {
        adjusted_foreign_income: limits.adjusted_foreign_income,
        income_tax_limit: limits.income_tax_limit,
        reconstruction_tax_limit: limits.reconstruction_tax_limit,
        prefectural_tax_limit: limits.prefectural_tax_limit,
        municipal_tax_limit: limits.municipal_tax_limit,
        local_tax_limit: limits.local_tax_limit,
        income_tax_credit: credits.income,
        reconstruction_tax_credit: credits.reconstruction,
        prefectural_tax_credit: credits.prefectural,
        municipal_tax_credit: credits.municipal,
        carried_income_tax_credit: totals.income,
        carried_prefectural_tax_credit: totals.prefectural,
        carried_municipal_tax_credit: totals.municipal,
        excess_current_year: credits.excess,
        income_margin_current_year: credits.income_margin,
        prefectural_margin_current_year: credits.prefectural_margin,
        municipal_margin_current_year: credits.municipal_margin,
        carryover_used: totals.used.into_values().collect(),
        carryover_out,
        assumptions: ASSUMPTIONS.iter().map(|s| (*s).to_owned()).collect(),
        sources: SOURCES.to_vec(),
        disclaimer: DISCLAIMER,
    })
}

#[cfg(test)]
mod tests;
