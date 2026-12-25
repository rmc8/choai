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

/// 申告する上場株式等の配当等の課税方法（法令どおり全額について一括選択・No.1331）。
///
/// `Separate` は申告分離課税、`General` は総合課税（配当控除の対象）。
/// 申告不要は口座単位の [`DividendTaxation::Omit`]。利子所得は総合課税を選択できない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum DividendTaxationMethod {
    /// 申告分離課税（15.315%）。
    #[default]
    Separate,
    /// 総合課税（累進税率・配当控除）。
    General,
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
    /// 総合課税選択で総所得金額に算入されるか。
    pub general: bool,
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
    /// 申告対象の外国源泉税の円換算合計（円）。
    pub foreign_tax: Yen,
    /// 総合課税選択分の国内株式の剰余金配当等（円）。
    pub general_stock_dividends: Yen,
    /// 総合課税選択分の証券投資信託の収益の分配（円）。
    pub general_fund_distributions: Yen,
    /// 総合課税選択分の外国法人の配当等（円。配当控除対象外）。
    pub general_foreign_dividends: Yen,
    /// 総合課税選択分の配当所得合計（円）。
    pub general_dividend_income: Yen,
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
    /// 申告する上場株式等の配当等の課税方法（申告対象全額で一括選択。未指定は `Separate`）。
    pub dividend_method: DividendTaxationMethod,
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
    /// 損益通算後・繰越控除前の申告対象の譲渡所得等の金額（円。負なら本年の譲渡損失の残）。
    pub listed_gain_after_offset: Yen,
    /// 損益通算後・繰越控除前の配当所得等＋利子所得の金額（円）。
    pub dividend_income_after_offset: Yen,
    /// 損益通算・繰越控除後の申告対象の譲渡所得等の金額（円）。
    pub listed_gain_after: Yen,
    /// 同後の配当所得等の金額（円）。
    pub dividend_income_after: Yen,
    /// 同後の利子所得の金額（円）。
    pub interest_income_after: Yen,
    /// 前年以前の繰越損失のうち譲渡所得等から控除した額（円）。
    pub carryover_used_on_listed_gain: Yen,
    /// 前年以前の繰越損失のうち配当等・利子所得から控除した額（円）。
    pub carryover_used_on_dividends: Yen,
    /// 課税標準（1,000 円未満切捨て。円）。
    pub taxable_base: Yen,
    /// 所得税（課税標準 × 15%）。
    pub income_tax: Yen,
    /// 復興特別所得税（所得税 × 2.1% の 1 円未満切捨て）。
    pub reconstruction_tax: Yen,
    /// 所得税と復興特別所得税の合計（100 円未満切捨て）。
    pub total_tax: Yen,
    /// 証券記録から算定した国外所得金額（外国上場株式等の申告対象配当等 + 譲渡所得等、
    /// 合計が負なら 0）。
    pub foreign_source_income: Yen,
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
    let (dividends, out_of_year_income, dividend_foreign_source) = aggregate_dividends(
        input.income,
        year,
        &accounts,
        &instruments,
        &taxation,
        input.dividend_method,
    )?;
    validate_omitted_with_loss(&accounts, &taxation, &disposal)?;
    let carryovers = validate_carryovers(input.tax_year, input.carryover_losses)?;
    let flow = offset_and_carryover(
        input.tax_year,
        disposal.listed_gain,
        &dividends,
        &carryovers,
    )?;
    let taxes = compute_taxes(&flow, disposal.reported_withholding_tax, &dividends)?;
    let mut foreign_source = dividend_foreign_source;
    for group in &disposal.groups {
        if group.reported && group.kind == super::types::InstrumentKind::ForeignListedStock {
            foreign_source = foreign_source.checked_add(group.gain)?;
        }
    }
    let foreign_source_income = foreign_source.max(Yen::ZERO);
    let assumptions = build_assumptions(
        rules,
        input.tax_year,
        out_of_year_income,
        flow.decayed_loss,
        input.dividend_method,
        &disposal.assumptions,
    );
    Ok(ListedSecuritiesTaxResult {
        tax_year: input.tax_year,
        disposal,
        dividends,
        disposal_loss_used_against_dividends: flow.disposal_loss_used,
        carryover_used: flow.carryover_used,
        carryover_out: flow.carryover_out,
        listed_gain_after_offset: flow.listed_gain_after_offset,
        dividend_income_after_offset: flow.dividend_income_after_offset,
        listed_gain_after: flow.listed_gain_after,
        dividend_income_after: flow.dividend_income_after,
        interest_income_after: flow.interest_income_after,
        carryover_used_on_listed_gain: flow.carryover_used_on_listed_gain,
        carryover_used_on_dividends: flow.carryover_used_on_dividends,
        taxable_base: taxes.taxable_base,
        income_tax: taxes.income_tax,
        reconstruction_tax: taxes.reconstruction_tax,
        total_tax: taxes.total_tax,
        foreign_source_income,
        withholding_tax: taxes.withholding_tax,
        filing_tax: taxes.filing_tax,
        assumptions,
        sources: SOURCES.to_vec(),
        disclaimer: DISCLAIMER,
    })
}

impl ListedSecuritiesTaxResult {
    /// 所得税全体への接続サマリーを作る。
    #[must_use]
    pub fn to_tax_summary(&self) -> crate::tax::SecuritiesTaxSummary {
        crate::tax::SecuritiesTaxSummary {
            tax_year: self.tax_year,
            rsu_salary_revenue: self.disposal.rsu_salary_revenue,
            general_dividends: crate::tax::GeneralDividendIncome {
                domestic_stock: self.dividends.general_stock_dividends,
                fund_distribution: self.dividends.general_fund_distributions,
                foreign: self.dividends.general_foreign_dividends,
            },
            separate_listed_gain_before: self.disposal.listed_gain,
            separate_listed_gain_after: self.listed_gain_after,
            separate_dividend_before: self.dividends.separate_dividend_income,
            separate_dividend_after: self.dividend_income_after,
            separate_interest_before: self.dividends.separate_interest_income,
            separate_interest_after: self.interest_income_after,
            reported_withholding_tax: self.withholding_tax,
            foreign_tax_paid: self.dividends.foreign_tax,
            foreign_source_income: self.foreign_source_income,
        }
    }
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

#[derive(Clone, Copy, PartialEq, Eq)]
enum DividendRoute {
    Separate,
    General,
}

struct DividendAccum {
    groups: BTreeMap<(i64, i64, &'static str), DividendGroup>,
    separate_dividend_income: Yen,
    separate_interest_income: Yen,
    general_stock_dividends: Yen,
    general_fund_distributions: Yen,
    general_foreign_dividends: Yen,
    foreign_source: Yen,
    omitted_income: Yen,
    nisa_income: Yen,
    special_returns: Yen,
    withholding_tax: Yen,
    foreign_tax: Yen,
}

impl Default for DividendAccum {
    fn default() -> Self {
        Self {
            groups: BTreeMap::new(),
            separate_dividend_income: Yen::ZERO,
            separate_interest_income: Yen::ZERO,
            general_stock_dividends: Yen::ZERO,
            general_fund_distributions: Yen::ZERO,
            general_foreign_dividends: Yen::ZERO,
            foreign_source: Yen::ZERO,
            omitted_income: Yen::ZERO,
            nisa_income: Yen::ZERO,
            special_returns: Yen::ZERO,
            withholding_tax: Yen::ZERO,
            foreign_tax: Yen::ZERO,
        }
    }
}

impl DividendAccum {
    fn add_item(
        &mut self,
        item: &SecuritiesIncome,
        accounts: &HashMap<i64, &SecuritiesAccount>,
        instruments: &HashMap<i64, &SecuritiesInstrument>,
        taxation: &HashMap<i64, DividendTaxation>,
        method: DividendTaxationMethod,
    ) -> Result<(), SecuritiesError> {
        let account = accounts
            .get(&item.account_id)
            .ok_or(SecuritiesError::UnknownAccount {
                account_id: item.account_id,
            })?;
        let instrument =
            instruments
                .get(&item.instrument_id)
                .ok_or(SecuritiesError::UnknownInstrument {
                    instrument_id: item.instrument_id,
                })?;
        let selected = taxation
            .get(&item.account_id)
            .copied()
            .unwrap_or(DividendTaxation::Separate);
        let is_nisa = account.kind == AccountKind::Nisa;
        let is_special = item.kind == IncomeKind::SpecialReturn;
        let reported = !is_nisa && !is_special && selected == DividendTaxation::Separate;
        let general = reported
            && item.kind != IncomeKind::Interest
            && method == DividendTaxationMethod::General;
        if is_special {
            self.special_returns = self.special_returns.checked_add(item.yen_gross_amount)?;
        }
        if is_nisa {
            self.nisa_income = self.nisa_income.checked_add(item.yen_gross_amount)?;
        } else if !is_special && !reported {
            self.omitted_income = self.omitted_income.checked_add(item.yen_gross_amount)?;
        }
        if reported {
            let route = if general {
                DividendRoute::General
            } else {
                DividendRoute::Separate
            };
            self.route_reported(item, instrument.kind, route)?;
        }
        let entry = self
            .groups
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
                general,
                gross_amount: Yen::ZERO,
                withholding_tax: Yen::ZERO,
                foreign_tax: Yen::ZERO,
            });
        entry.gross_amount = entry.gross_amount.checked_add(item.yen_gross_amount)?;
        if reported {
            entry.withholding_tax = entry.withholding_tax.checked_add(item.withholding_tax)?;
            entry.foreign_tax = entry.foreign_tax.checked_add(item.yen_foreign_tax)?;
        }
        Ok(())
    }

    fn route_reported(
        &mut self,
        item: &SecuritiesIncome,
        kind: super::types::InstrumentKind,
        route: DividendRoute,
    ) -> Result<(), SecuritiesError> {
        if item.kind == IncomeKind::Interest {
            self.separate_interest_income = self
                .separate_interest_income
                .checked_add(item.yen_gross_amount)?;
        } else if route == DividendRoute::General {
            match kind {
                super::types::InstrumentKind::ListedStock => {
                    self.general_stock_dividends = self
                        .general_stock_dividends
                        .checked_add(item.yen_gross_amount)?;
                }
                super::types::InstrumentKind::MutualFund => {
                    self.general_fund_distributions = self
                        .general_fund_distributions
                        .checked_add(item.yen_gross_amount)?;
                }
                super::types::InstrumentKind::ForeignListedStock => {
                    self.general_foreign_dividends = self
                        .general_foreign_dividends
                        .checked_add(item.yen_gross_amount)?;
                }
                _ => {
                    self.separate_dividend_income = self
                        .separate_dividend_income
                        .checked_add(item.yen_gross_amount)?;
                }
            }
        } else {
            self.separate_dividend_income = self
                .separate_dividend_income
                .checked_add(item.yen_gross_amount)?;
        }
        self.withholding_tax = self.withholding_tax.checked_add(item.withholding_tax)?;
        self.foreign_tax = self.foreign_tax.checked_add(item.yen_foreign_tax)?;
        if kind == super::types::InstrumentKind::ForeignListedStock {
            self.foreign_source = self.foreign_source.checked_add(item.yen_gross_amount)?;
        }
        Ok(())
    }

    fn finish(self) -> Result<(DividendBreakdown, Yen), SecuritiesError> {
        let general_dividend_income = self
            .general_stock_dividends
            .checked_add(self.general_fund_distributions)?
            .checked_add(self.general_foreign_dividends)?;
        Ok((
            DividendBreakdown {
                groups: self.groups.into_values().collect(),
                separate_dividend_income: self.separate_dividend_income,
                separate_interest_income: self.separate_interest_income,
                omitted_income: self.omitted_income,
                nisa_income: self.nisa_income,
                special_returns: self.special_returns,
                withholding_tax: self.withholding_tax,
                foreign_tax: self.foreign_tax,
                general_stock_dividends: self.general_stock_dividends,
                general_fund_distributions: self.general_fund_distributions,
                general_foreign_dividends: self.general_foreign_dividends,
                general_dividend_income,
            },
            self.foreign_source,
        ))
    }
}

/// 収益を口座・銘柄・収益区分ごとに集計する。年分外の収益件数も返す。
fn aggregate_dividends(
    income: &[SecuritiesIncome],
    year: i32,
    accounts: &HashMap<i64, &SecuritiesAccount>,
    instruments: &HashMap<i64, &SecuritiesInstrument>,
    taxation: &HashMap<i64, DividendTaxation>,
    method: DividendTaxationMethod,
) -> Result<(DividendBreakdown, i64, Yen), SecuritiesError> {
    let mut accum = DividendAccum::default();
    let mut out_of_year = 0_i64;
    for item in income {
        if item.paid_on.year() != year {
            if item.paid_on.year() > year {
                out_of_year += 1;
            }
            continue;
        }
        accum.add_item(item, accounts, instruments, taxation, method)?;
    }
    let (breakdown, foreign_source) = accum.finish()?;
    Ok((breakdown, out_of_year, foreign_source))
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
    listed_gain_after_offset: Yen,
    dividend_income_after_offset: Yen,
    listed_gain_after: Yen,
    dividend_income_after: Yen,
    interest_income_after: Yen,
    carryover_used_on_listed_gain: Yen,
    carryover_used_on_dividends: Yen,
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
    let listed_gain_after_offset = if listed_gain > Yen::ZERO {
        listed_after
    } else {
        Yen::ZERO.checked_sub(current_loss)?
    };
    let dividend_income_after_offset = dividend_after.checked_add(interest_after)?;
    let mut carryover_used = Vec::new();
    let mut carryover_out = Vec::new();
    let mut decayed_loss = Yen::ZERO;
    let mut carryover_used_on_listed_gain = Yen::ZERO;
    let mut carryover_used_on_dividends = Yen::ZERO;
    let apply = |loss: &CarryoverLoss,
                 listed: &mut Yen,
                 dividend: &mut Yen,
                 interest: &mut Yen|
     -> Result<(Yen, Yen, Yen), SecuritiesError> {
        let mut available = loss.amount;
        let before_listed = *listed;
        let before_dividends = dividend.checked_add(*interest)?;
        take_from(listed, &mut available)?;
        take_from(dividend, &mut available)?;
        take_from(interest, &mut available)?;
        let used_listed = before_listed.checked_sub(*listed)?;
        let used_dividends = before_dividends.checked_sub(dividend.checked_add(*interest)?)?;
        Ok((
            loss.amount.checked_sub(available)?,
            used_listed,
            used_dividends,
        ))
    };
    for loss in carryovers {
        let (used, used_listed, used_dividends) = apply(
            loss,
            &mut listed_after,
            &mut dividend_after,
            &mut interest_after,
        )?;
        carryover_used_on_listed_gain = carryover_used_on_listed_gain.checked_add(used_listed)?;
        carryover_used_on_dividends = carryover_used_on_dividends.checked_add(used_dividends)?;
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
        listed_gain_after_offset,
        dividend_income_after_offset,
        listed_gain_after: listed_after,
        dividend_income_after: dividend_after,
        interest_income_after: interest_after,
        carryover_used_on_listed_gain,
        carryover_used_on_dividends,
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
    let dividend_base_raw = flow
        .dividend_income_after
        .checked_add(flow.interest_income_after)?;
    let listed_base = floor_to(flow.listed_gain_after.max(Yen::ZERO), 1_000)?;
    let dividend_base = floor_to(dividend_base_raw, 1_000)?;
    let taxable_base = listed_base.checked_add(dividend_base)?;
    let income_tax =
        mul_div_floor(listed_base, 15, 100)?.checked_add(mul_div_floor(dividend_base, 15, 100)?)?;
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
    dividend_method: DividendTaxationMethod,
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
        "総合課税の税額・配当控除・外国税額控除・住民税 5%・申告書欄マッピングは含まない（所得税全体への接続は calculate_income_tax_with_securities）"
            .to_owned(),
        match dividend_method {
            DividendTaxationMethod::Separate => {
                "上場株式等の配当等は申告分離課税を選択（配当控除なし）".to_owned()
            }
            DividendTaxationMethod::General => {
                "上場株式等の配当等は総合課税を選択（配当控除は接続計算で適用。利子所得は申告分離のまま）"
                    .to_owned()
            }
        },
    ];
    assumptions.extend(disposal_assumptions.iter().cloned());
    assumptions
}

#[cfg(test)]
mod tests;
