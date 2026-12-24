//! 上場株式等の配当・利子所得、損益通算、3 年繰越控除、分離課税の税額（第 2b ゲート）。
//!
//! 扱う範囲:
//! - 上場株式等の配当等・公募株式投資信託の分配金（配当所得）、MMF・特定公社債等の利子等（利子所得）の
//!   申告分離 / 申告不要 / NISA 非課税の集計と源泉徴収税額
//! - 元本払戻金（特別分配金）は非課税（取得費の減額は [`super::calculate_disposal_tax`] が行う）
//! - 当年の上場株式等の譲渡損失と申告分離選択の配当・利子所得の損益通算、翌年以後 3 年の繰越控除
//!   （繰越控除はまず譲渡所得等、残りを配当所得等・利子所得の順）
//! - 分離課税分の課税標準（1,000 円未満切捨て）・所得税 15%・復興特別所得税 2.1%・
//!   源泉徴収税額との差引（申告納税額は正なら 100 円未満切捨て、還付はそのまま）
//!
//! 含まないもの: 総合課税（累進税率・配当控除）、外国税額控除、`IncomeTaxInput` への接続、
//! 申告書欄マッピング、住民税、一般株式等（第 2c–2d ゲート・V1 外）。

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{SourceRef, TaxYear, Yen, floor_to, mul_div_floor};

use super::SecuritiesError;
use super::disposal::{
    AccountReporting, DisposalRules, DisposalTaxInput, DisposalTaxResult, calculate_disposal_tax,
    disposal_rules,
};
use super::income::SecuritiesIncome;
use super::rsu::RsuVest;
use super::transaction::SecuritiesTransaction;
use super::types::{AccountKind, IncomeKind, SecuritiesAccount, SecuritiesInstrument};

/// 計算結果の免責文言（`tax-calc` と同じ）。
const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。確定申告前に最新の法令・公表資料と照合してください。";

/// 出典（2026-12-25 確認）。
static SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "国税庁 No.1331 上場株式等の配当等に係る申告分離課税制度",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1331.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 No.1330 配当金を受け取ったとき(配当所得)",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1330.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 No.1474 上場株式等に係る譲渡損失の損益通算及び繰越控除",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1474.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "租税特別措置法関係通達 37の12の2 上場株式等に係る譲渡損失の損益通算及び繰越控除",
        url: "https://www.nta.go.jp/law/tsutatsu/kobetsu/shotoku/sochiho/020624/sanrin/1273/37_12_2/01.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 確定申告書等作成コーナー 特定口座（源泉徴収あり）内で受け入れた配当等と譲渡損失との損益通算",
        url: "https://www.keisan.nta.go.jp/r7yokuaru/cat2/cat21/cat219/kabushikijototokurei/sonekitsusan.html",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 令和8年分 株式等の譲渡所得等の申告のしかた（第三表）",
        url: "https://www.nta.go.jp/taxes/shiraberu/shinkoku/tebiki/2026/pdf/Q/Q1.pdf",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税通則法第119条 国税の確定金額の端数計算等",
        url: "https://www.nta.go.jp/law/tsutatsu/kihon/tsusoku/09/01/119.htm",
        checked: "2026-12-25",
    },
];

/// 上場株式等の配当等・利子等の課税方法（口座・年分の入力）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DividendTaxation {
    /// 申告分離課税を選択（所得に算入し、損益通算・繰越控除の対象、源泉徴収税額を控除）。
    Separate,
    /// 申告不要（所得・税額とも対象外。源泉徴収で完結し、合計所得金額にも含めない）。
    Omit,
}

/// 口座ごとの配当等の課税方法。指定のない口座は [`DividendTaxation::Separate`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DividendTaxationEntry {
    /// 口座 ID。
    pub account_id: i64,
    /// 課税方法。
    pub taxation: DividendTaxation,
}

/// 前年以前 3 年内に生じた上場株式等に係る譲渡損失の未控除残高。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarryoverLoss {
    /// 損失が生じた年分。
    pub year: TaxYear,
    /// 控除されていない損失の残高（円、正の金額）。
    pub amount: Yen,
}

/// 繰越控除で実際に控除した年別の額。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CarryoverUsed {
    /// 損失が生じた年分。
    pub year: TaxYear,
    /// その年分の損失から控除した額（円）。
    pub amount: Yen,
}

/// 口座・銘柄・収益区分ごとの配当等の明細。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DividendGroup {
    /// 口座 ID。
    pub account_id: i64,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 収益区分。
    pub kind: IncomeKind,
    /// 口座の課税方法（NISA・元本払戻金は選択によらず `Separate` 表示）。
    pub taxation: DividendTaxation,
    /// 申告対象か（NISA・申告不要・元本払戻金は `false`）。
    pub reported: bool,
    /// 円換算した収入金額（TTM）の合計。
    pub gross_amount: Yen,
    /// 国内源泉徴収税額の合計（申告対象か NISA 以外は 0）。
    pub withholding_tax: Yen,
    /// 外国源泉税の円換算合計（参考。控除は 2c）。
    pub foreign_tax: Yen,
}

/// 配当・利子所得の集計結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DividendBreakdown {
    /// 明細（口座 ID 昇順 → 銘柄 ID 昇順 → 収益区分の名前順）。
    pub groups: Vec<DividendGroup>,
    /// 申告分離選択の配当所得等の金額（円）。
    pub separate_dividend_income: Yen,
    /// 申告分離選択の利子所得の金額（円）。
    pub separate_interest_income: Yen,
    /// 申告不要選択の配当等・利子等の合計（円。非申告）。
    pub omitted_income: Yen,
    /// NISA 口座の配当等・利子等の合計（円。非課税）。
    pub nisa_income: Yen,
    /// 元本払戻金（特別分配金）の合計（円。非課税）。
    pub special_returns: Yen,
    /// 申告対象の国内源泉徴収税額の合計（円）。
    pub withholding_tax: Yen,
    /// 申告対象の外国源泉税の円換算合計（円。控除は 2c）。
    pub foreign_tax: Yen,
}

/// 上場株式等の計算入力。DB に依存しない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSecuritiesTaxInput<'a> {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 口座一覧。
    pub accounts: &'a [SecuritiesAccount],
    /// 銘柄一覧。
    pub instruments: &'a [SecuritiesInstrument],
    /// 取引一覧（年分外を含んでよい）。
    pub transactions: &'a [SecuritiesTransaction],
    /// RSU 受給一覧（年分外を含んでよい）。
    pub rsu_vests: &'a [RsuVest],
    /// 収益一覧（年分外を含んでよい）。
    pub income: &'a [SecuritiesIncome],
    /// 譲渡所得等の口座ごとの申告区分（2a と同じ。未指定は `Report`）。
    pub reporting: &'a [(i64, AccountReporting)],
    /// 配当・利子の口座ごとの課税方法（未指定は `Separate`）。
    pub dividend_taxation: &'a [DividendTaxationEntry],
    /// 前年以前 3 年内の譲渡損失の未控除残高。
    pub carryover_losses: &'a [CarryoverLoss],
}

/// 年分の上場株式等の税額計算結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedSecuritiesTaxResult {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 2a の譲渡所得等の計算結果（特別分配金の取得費減額を反映）。
    pub disposal: DisposalTaxResult,
    /// 配当・利子所得の集計。
    pub dividends: DividendBreakdown,
    /// 当年の損益通算で譲渡損失から控除した配当等・利子等の額（円）。
    pub disposal_loss_used_against_dividends: Yen,
    /// 繰越控除で実際に控除した年別の額。
    pub carryover_used: Vec<CarryoverUsed>,
    /// 翌年へ引き継ぐ繰越損失の残高（年昇順。失効分は含まない）。
    pub carryover_out: Vec<CarryoverLoss>,
    /// 損益通算・繰越控除後の申告対象の譲渡所得等の金額（円）。
    pub listed_gain_after: Yen,
    /// 同後の配当所得等の金額（円）。
    pub dividend_income_after: Yen,
    /// 同後の利子所得の金額（円）。
    pub interest_income_after: Yen,
    /// 課税標準（1,000 円未満切捨て。円）。
    pub taxable_base: Yen,
    /// 所得税（課税標準 × 15%）。
    pub income_tax: Yen,
    /// 復興特別所得税（所得税 × 2.1% の 1 円未満切捨て）。
    pub reconstruction_tax: Yen,
    /// 所得税と復興特別所得税の合計（100 円未満切捨て）。
    pub total_tax: Yen,
    /// 申告対象の源泉徴収税額（譲渡 + 配当等・利子等）。
    pub withholding_tax: Yen,
    /// 申告納税額（正: 100 円未満切捨て、負: 還付としてそのまま）。
    pub filing_tax: Yen,
    /// 前提。
    pub assumptions: Vec<String>,
    /// 出典。
    pub sources: Vec<SourceRef>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

/// 年分の上場株式等の配当・利子所得、損益通算、繰越控除、分離課税の税額を計算する。
///
/// # Errors
///
/// 未対応年分（[`SecuritiesError::UnsupportedTaxYear`]）、口座の未知・課税方法の重複、
/// 繰越損失の重複・範囲外・非正、2a の譲渡所得等の計算エラー、金額のオーバーフロー。
pub fn calculate_listed_securities_tax(
    input: &ListedSecuritiesTaxInput<'_>,
) -> Result<ListedSecuritiesTaxResult, SecuritiesError> {
    let rules = disposal_rules(input.tax_year)?;
    let year = input.tax_year.year();
    let accounts = account_map(input.accounts);
    let instruments = instrument_map(input.instruments);
    let taxation = resolve_dividend_taxation(&accounts, input.dividend_taxation)?;
    let disposal = calculate_disposal_tax(&DisposalTaxInput {
        tax_year: input.tax_year,
        accounts: input.accounts,
        instruments: input.instruments,
        transactions: input.transactions,
        rsu_vests: input.rsu_vests,
        income: input.income,
        reporting: input.reporting,
    })?;
    let (dividends, out_of_year_income) =
        aggregate_dividends(input.income, year, &accounts, &instruments, &taxation)?;
    validate_omitted_with_loss(&accounts, &taxation, &disposal)?;
    let carryovers = validate_carryovers(input.tax_year, input.carryover_losses)?;
    let flow = offset_and_carryover(
        input.tax_year,
        disposal.listed_gain,
        &dividends,
        &carryovers,
    )?;
    let taxes = compute_taxes(&flow, disposal.reported_withholding_tax, &dividends)?;
    let assumptions = build_assumptions(
        rules,
        input.tax_year,
        out_of_year_income,
        flow.decayed_loss,
        &disposal.assumptions,
    );
    Ok(ListedSecuritiesTaxResult {
        tax_year: input.tax_year,
        disposal,
        dividends,
        disposal_loss_used_against_dividends: flow.disposal_loss_used,
        carryover_used: flow.carryover_used,
        carryover_out: flow.carryover_out,
        listed_gain_after: flow.listed_gain_after,
        dividend_income_after: flow.dividend_income_after,
        interest_income_after: flow.interest_income_after,
        taxable_base: taxes.taxable_base,
        income_tax: taxes.income_tax,
        reconstruction_tax: taxes.reconstruction_tax,
        total_tax: taxes.total_tax,
        withholding_tax: taxes.withholding_tax,
        filing_tax: taxes.filing_tax,
        assumptions,
        sources: SOURCES.to_vec(),
        disclaimer: DISCLAIMER,
    })
}

fn account_map(accounts: &[SecuritiesAccount]) -> HashMap<i64, &SecuritiesAccount> {
    accounts
        .iter()
        .map(|account| (account.id, account))
        .collect()
}

fn instrument_map(instruments: &[SecuritiesInstrument]) -> HashMap<i64, &SecuritiesInstrument> {
    instruments
        .iter()
        .map(|instrument| (instrument.id, instrument))
        .collect()
}

fn resolve_dividend_taxation(
    accounts: &HashMap<i64, &SecuritiesAccount>,
    entries: &[DividendTaxationEntry],
) -> Result<HashMap<i64, DividendTaxation>, SecuritiesError> {
    let mut taxation: HashMap<i64, DividendTaxation> = HashMap::new();
    for entry in entries {
        if !accounts.contains_key(&entry.account_id) {
            return Err(SecuritiesError::UnknownAccount {
                account_id: entry.account_id,
            });
        }
        if taxation.insert(entry.account_id, entry.taxation).is_some() {
            return Err(SecuritiesError::DuplicateDividendTaxation {
                account_id: entry.account_id,
            });
        }
    }
    Ok(taxation)
}

/// 収益を口座・銘柄・収益区分ごとに集計する。年分外の収益件数も返す。
fn aggregate_dividends(
    income: &[SecuritiesIncome],
    year: i32,
    accounts: &HashMap<i64, &SecuritiesAccount>,
    instruments: &HashMap<i64, &SecuritiesInstrument>,
    taxation: &HashMap<i64, DividendTaxation>,
) -> Result<(DividendBreakdown, i64), SecuritiesError> {
    let mut groups: BTreeMap<(i64, i64, &'static str), DividendGroup> = BTreeMap::new();
    let mut separate_dividend_income = Yen::ZERO;
    let mut separate_interest_income = Yen::ZERO;
    let mut omitted_income = Yen::ZERO;
    let mut nisa_income = Yen::ZERO;
    let mut special_returns = Yen::ZERO;
    let mut withholding_tax = Yen::ZERO;
    let mut foreign_tax = Yen::ZERO;
    let mut out_of_year = 0_i64;
    for item in income {
        if item.paid_on.year() != year {
            if item.paid_on.year() > year {
                out_of_year += 1;
            }
            continue;
        }
        let account = accounts
            .get(&item.account_id)
            .ok_or(SecuritiesError::UnknownAccount {
                account_id: item.account_id,
            })?;
        if !instruments.contains_key(&item.instrument_id) {
            return Err(SecuritiesError::UnknownInstrument {
                instrument_id: item.instrument_id,
            });
        }
        let selected = taxation
            .get(&item.account_id)
            .copied()
            .unwrap_or(DividendTaxation::Separate);
        let is_nisa = account.kind == AccountKind::Nisa;
        let is_special = item.kind == IncomeKind::SpecialReturn;
        let reported = !is_nisa && !is_special && selected == DividendTaxation::Separate;
        if is_special {
            special_returns = special_returns.checked_add(item.yen_gross_amount)?;
        }
        if is_nisa {
            nisa_income = nisa_income.checked_add(item.yen_gross_amount)?;
        } else if !is_special && !reported {
            omitted_income = omitted_income.checked_add(item.yen_gross_amount)?;
        }
        if reported {
            match item.kind {
                IncomeKind::Interest => {
                    separate_interest_income =
                        separate_interest_income.checked_add(item.yen_gross_amount)?;
                }
                _ => {
                    separate_dividend_income =
                        separate_dividend_income.checked_add(item.yen_gross_amount)?;
                }
            }
            withholding_tax = withholding_tax.checked_add(item.withholding_tax)?;
            foreign_tax = foreign_tax.checked_add(item.yen_foreign_tax)?;
        }
        let entry = groups
            .entry((item.account_id, item.instrument_id, item.kind.as_str()))
            .or_insert(DividendGroup {
                account_id: item.account_id,
                instrument_id: item.instrument_id,
                kind: item.kind,
                taxation: if is_special {
                    DividendTaxation::Separate
                } else {
                    selected
                },
                reported,
                gross_amount: Yen::ZERO,
                withholding_tax: Yen::ZERO,
                foreign_tax: Yen::ZERO,
            });
        entry.gross_amount = entry.gross_amount.checked_add(item.yen_gross_amount)?;
        if reported {
            entry.withholding_tax = entry.withholding_tax.checked_add(item.withholding_tax)?;
            entry.foreign_tax = entry.foreign_tax.checked_add(item.yen_foreign_tax)?;
        }
    }
    Ok((
        DividendBreakdown {
            groups: groups.into_values().collect(),
            separate_dividend_income,
            separate_interest_income,
            omitted_income,
            nisa_income,
            special_returns,
            withholding_tax,
            foreign_tax,
        },
        out_of_year,
    ))
}

/// 申告対象の譲渡損失がある特定口座（源泉徴収あり）の配当等を申告不要にすることはできない
/// （No.1474 注記・作成コーナー「特定口座（源泉徴収あり）内で受け入れた配当等と譲渡損失との損益通算」）。
fn validate_omitted_with_loss(
    accounts: &HashMap<i64, &SecuritiesAccount>,
    taxation: &HashMap<i64, DividendTaxation>,
    disposal: &DisposalTaxResult,
) -> Result<(), SecuritiesError> {
    for (account_id, selected) in taxation {
        if *selected != DividendTaxation::Omit {
            continue;
        }
        let Some(account) = accounts.get(account_id) else {
            continue;
        };
        if account.kind != AccountKind::SpecifiedWithholding {
            continue;
        }
        let has_reported_loss = disposal.groups.iter().any(|group| {
            group.account_id == Some(*account_id) && group.reported && group.gain < Yen::ZERO
        });
        if has_reported_loss {
            return Err(SecuritiesError::OmitNotAllowedWithReportedLoss {
                account_id: *account_id,
            });
        }
    }
    Ok(())
}

fn validate_carryovers(
    tax_year: TaxYear,
    losses: &[CarryoverLoss],
) -> Result<Vec<CarryoverLoss>, SecuritiesError> {
    let mut sorted = Vec::with_capacity(losses.len());
    let mut seen = std::collections::BTreeSet::new();
    for loss in losses {
        let year = loss.year.year();
        if loss.amount.as_i64() <= 0 {
            return Err(SecuritiesError::NonPositiveCarryoverAmount {
                year,
                amount: loss.amount.as_i64(),
            });
        }
        if year < tax_year.year() - 3 || year >= tax_year.year() {
            return Err(SecuritiesError::CarryoverOutOfRange {
                year,
                tax_year: tax_year.year(),
            });
        }
        if !seen.insert(year) {
            return Err(SecuritiesError::DuplicateCarryover(year));
        }
        sorted.push(loss.clone());
    }
    sorted.sort_by_key(|loss| loss.year);
    Ok(sorted)
}

/// 損益通算と繰越控除の結果。
struct OffsetFlow {
    disposal_loss_used: Yen,
    carryover_used: Vec<CarryoverUsed>,
    carryover_out: Vec<CarryoverLoss>,
    listed_gain_after: Yen,
    dividend_income_after: Yen,
    interest_income_after: Yen,
    decayed_loss: Yen,
}

fn take_from(target: &mut Yen, available: &mut Yen) -> Result<(), SecuritiesError> {
    let used = if *target < *available {
        *target
    } else {
        *available
    };
    *target = target.checked_sub(used)?;
    *available = available.checked_sub(used)?;
    Ok(())
}

fn offset_and_carryover(
    tax_year: TaxYear,
    listed_gain: Yen,
    dividends: &DividendBreakdown,
    carryovers: &[CarryoverLoss],
) -> Result<OffsetFlow, SecuritiesError> {
    let mut listed_after = if listed_gain > Yen::ZERO {
        listed_gain
    } else {
        Yen::ZERO
    };
    let mut dividend_after = dividends.separate_dividend_income;
    let mut interest_after = dividends.separate_interest_income;
    let mut current_loss = Yen::ZERO;
    let mut disposal_loss_used = Yen::ZERO;
    if listed_gain < Yen::ZERO {
        // 当年の譲渡損失を、申告分離選択の配当所得等 → 利子所得の順に通算する。
        let loss = Yen::ZERO.checked_sub(listed_gain)?;
        let mut available = loss;
        take_from(&mut dividend_after, &mut available)?;
        take_from(&mut interest_after, &mut available)?;
        disposal_loss_used = loss.checked_sub(available)?;
        current_loss = available;
    }
    let mut carryover_used = Vec::new();
    let mut carryover_out = Vec::new();
    let mut decayed_loss = Yen::ZERO;
    let apply = |loss: &CarryoverLoss,
                 listed: &mut Yen,
                 dividend: &mut Yen,
                 interest: &mut Yen|
     -> Result<Yen, SecuritiesError> {
        let mut available = loss.amount;
        take_from(listed, &mut available)?;
        take_from(dividend, &mut available)?;
        take_from(interest, &mut available)?;
        Ok(loss.amount.checked_sub(available)?)
    };
    for loss in carryovers {
        let used = apply(
            loss,
            &mut listed_after,
            &mut dividend_after,
            &mut interest_after,
        )?;
        if used > Yen::ZERO {
            carryover_used.push(CarryoverUsed {
                year: loss.year,
                amount: used,
            });
        }
        let remaining = loss.amount.checked_sub(used)?;
        if remaining > Yen::ZERO {
            if loss.year.year() >= tax_year.year() - 2 {
                carryover_out.push(CarryoverLoss {
                    year: loss.year,
                    amount: remaining,
                });
            } else {
                decayed_loss = decayed_loss.checked_add(remaining)?;
            }
        }
    }
    if current_loss > Yen::ZERO {
        carryover_out.push(CarryoverLoss {
            year: tax_year,
            amount: current_loss,
        });
    }
    carryover_out.sort_by_key(|loss| loss.year);
    Ok(OffsetFlow {
        disposal_loss_used,
        carryover_used,
        carryover_out,
        listed_gain_after: listed_after,
        dividend_income_after: dividend_after,
        interest_income_after: interest_after,
        decayed_loss,
    })
}

struct TaxAmounts {
    taxable_base: Yen,
    income_tax: Yen,
    reconstruction_tax: Yen,
    total_tax: Yen,
    withholding_tax: Yen,
    filing_tax: Yen,
}

fn compute_taxes(
    flow: &OffsetFlow,
    disposal_withholding: Yen,
    dividends: &DividendBreakdown,
) -> Result<TaxAmounts, SecuritiesError> {
    let base_raw = flow
        .listed_gain_after
        .checked_add(flow.dividend_income_after)?
        .checked_add(flow.interest_income_after)?;
    let taxable_base = floor_to(base_raw, 1_000)?;
    let income_tax = mul_div_floor(taxable_base, 15, 100)?;
    let reconstruction_tax = mul_div_floor(income_tax, 21, 1_000)?;
    let total_tax = floor_to(income_tax.checked_add(reconstruction_tax)?, 100)?;
    let withholding_tax = disposal_withholding.checked_add(dividends.withholding_tax)?;
    let difference = total_tax.checked_sub(withholding_tax)?;
    let filing_tax = if difference > Yen::ZERO {
        floor_to(difference, 100)?
    } else {
        difference
    };
    Ok(TaxAmounts {
        taxable_base,
        income_tax,
        reconstruction_tax,
        total_tax,
        withholding_tax,
        filing_tax,
    })
}

fn build_assumptions(
    rules: DisposalRules,
    tax_year: TaxYear,
    out_of_year_income: i64,
    decayed_loss: Yen,
    disposal_assumptions: &[String],
) -> Vec<String> {
    let mut assumptions = vec![
        format!(
            "{}の上場株式等の配当等・利子等のみ対象（年分外の収益 {out_of_year_income} 件は対象外）",
            rules.label()
        ),
        "配当等の課税方法は口座単位で選択（未指定は申告分離）。NISA は非課税、申告不要は所得・源泉徴収税額とも対象外"
            .to_owned(),
        "損益通算・繰越控除は申告分離を選択した配当所得等・利子所得のみ対象。控除順序はまず配当所得等、残りを利子所得（繰越控除はまず譲渡所得等、残りを配当所得等・利子所得）"
            .to_owned(),
        format!("期限切れで失効した繰越損失: {} 円", decayed_loss.as_i64()),
        "特定口座（源泉徴収あり）内の証券会社による通算は再計算せず、記録済みの源泉徴収税額を使う"
            .to_owned(),
        format!(
            "申告年分 {} の前年以前 3 年内の繰越損失のみ控除（3 年を超えた損失は失効）",
            tax_year.year()
        ),
        "負債利子の控除は行わない（必要経費 0）".to_owned(),
        "課税標準は 1,000 円未満切捨て、所得税 15%、復興特別所得税 2.1%（1 円未満切捨て）、合計と申告納税額（納付）は 100 円未満切捨て、還付はそのまま"
            .to_owned(),
        "総合課税（累進税率・配当控除）・外国税額控除・住民税 5%・申告書欄マッピングは含まない"
            .to_owned(),
    ];
    assumptions.extend(disposal_assumptions.iter().cloned());
    assumptions
}

#[cfg(test)]
mod tests {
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
}
