//! 上場株式等に係る譲渡所得等の計算（第 2a ゲート）。
//!
//! 扱う範囲:
//! - 取得費: 同一グループの総平均法に準ずる方法（買付手数料は取得価額に算入、1 単位当たり
//!   単価は 1 円未満切上げ、売却手数料は譲渡費用として控除）
//! - 年分: 受渡日（`trade_date`）・権利確定日（`vested_on`）の属する年
//! - グループ: 特定口座・NISA は（口座, 銘柄）、一般口座は銘柄ごとに口座をまたいで合算
//! - 申告要否: NISA は非課税で対象外、特定口座（源泉徴収あり）は口座ごとに申告 / 申告不要
//! - RSU: 権利確定を取得イベント（取得費は `yen_cost_amount` = TTS）として扱い、給与算入額
//!   （`yen_amount` = TTM）の年分合計を返す
//!
//! 含まないもの: 配当・利子所得、損益通算、3 年繰越控除、分離課税 20.315% の税額、外国税額控除、
//! 申告書欄マッピング（第 2b–2d ゲート）。

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{IsoDate, SourceRef, TaxYear, Yen};

use super::SecuritiesError;
use super::income::SecuritiesIncome;
use super::rsu::RsuVest;
use super::transaction::SecuritiesTransaction;
use super::types::{
    AccountKind, IncomeKind, InstrumentKind, SecuritiesAccount, SecuritiesInstrument,
    TransactionKind,
};

/// 計算結果の免責文言（`tax-calc` と同じ）。
const DISCLAIMER: &str = "本計算は概算であり、税務判断を代替しません。確定申告前に最新の法令・公表資料と照合してください。";

/// 出典（2026-12-25 確認）。
static SOURCES: &[SourceRef] = &[
    SourceRef {
        law: "国税庁 No.1463 株式等を譲渡したときの課税(申告分離課税)",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1463.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 No.1464 譲渡した株式等の取得費",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1464.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 No.1466 同一銘柄の株式等を2回以上にわたって購入している場合の取得費",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1466.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "租税特別措置法関係通達 37の10・37の11共-6 外貨で表示されている株式等に係る譲渡の対価の額等の邦貨換算",
        url: "https://www.nta.go.jp/law/tsutatsu/kobetsu/shotoku/sochiho/020624/sanrin/1273/37_10-11/01.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 No.1476 特定口座制度",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1476.htm",
        checked: "2026-12-25",
    },
    SourceRef {
        law: "国税庁 No.1535 NISA制度",
        url: "https://www.nta.go.jp/taxes/shiraberu/taxanswer/shotoku/1535.htm",
        checked: "2026-12-25",
    },
];

/// 口座ごとの申告区分。
///
/// `Omit`（申告不要）を指定できるのは特定口座（源泉徴収あり）のみ。
/// 指定のない口座は `Report` とみなす。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AccountReporting {
    /// 申告する（源泉徴収税額を申告納付に反映する）。
    Report,
    /// 申告不要（特定口座・源泉徴収ありのみ。源泉徴収税額も申告対象外）。
    Omit,
}

/// 年分ごとの規則（V1 は税率を持たないため、年分の妥当性と出典のみ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct DisposalRules {
    /// 対象年分。
    pub tax_year: TaxYear,
}

impl DisposalRules {
    /// 表示用の年分表記。
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}年分", self.tax_year.year())
    }
}

/// 年分の規則を返す。V1 は 2025（令和7年分）・2026（令和8年分）に対応する。
///
/// # Errors
///
/// 未対応の年分のとき [`SecuritiesError::UnsupportedTaxYear`]。
pub fn disposal_rules(tax_year: TaxYear) -> Result<DisposalRules, SecuritiesError> {
    match tax_year.year() {
        2025 | 2026 => Ok(DisposalRules { tax_year }),
        year => Err(SecuritiesError::UnsupportedTaxYear(year)),
    }
}

/// 譲渡所得等の計算入力。DB に依存しない。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisposalTaxInput<'a> {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// 口座一覧。
    pub accounts: &'a [SecuritiesAccount],
    /// 銘柄一覧。
    pub instruments: &'a [SecuritiesInstrument],
    /// 取引一覧（年分外を含んでよい。年分以前の取得は取得費の計算に使う）。
    pub transactions: &'a [SecuritiesTransaction],
    /// RSU 受給一覧（年分外を含んでよい）。
    pub rsu_vests: &'a [RsuVest],
    /// 収益一覧。元本払戻金（特別分配金）は取得費を減額する（年分外を含んでよい）。
    pub income: &'a [SecuritiesIncome],
    /// 口座ごとの申告区分。指定のない口座は [`AccountReporting::Report`]。
    pub reporting: &'a [(i64, AccountReporting)],
}

/// グループ（同一の取得費計算単位）ごとの譲渡所得等。
///
/// グループは（口座, 銘柄）または一般口座の銘柄単位（`account_id = None`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisposalGroup {
    /// 口座 ID。`None` は一般口座を銘柄単位で合算したグループ。
    pub account_id: Option<i64>,
    /// 銘柄 ID。
    pub instrument_id: i64,
    /// 銘柄区分。
    pub kind: InstrumentKind,
    /// 口座の申告区分（`account_id = None` の一般口座グループは [`AccountReporting::Report`]）。
    pub reporting: AccountReporting,
    /// 申告対象か（NISA・`Omit` は `false`）。
    pub reported: bool,
    /// 譲渡価額（円、売却・償還の合計）。
    pub proceeds: Yen,
    /// 取得費（円、売却・償還した分の総平均法による取得費の合計）。
    pub acquisition_cost: Yen,
    /// 譲渡費用（円、売却・償還の手数料の合計）。
    pub transfer_fees: Yen,
    /// 譲渡損益（`proceeds − acquisition_cost − transfer_fees`。負なら損失）。
    pub gain: Yen,
    /// 売却・償還時の源泉徴収税額の合計（円、所得税及び復興特別所得税。NISA は 0）。
    pub withholding_tax: Yen,
    /// 年末残数量（年分末の保有数。年初からの取得・売却をすべて反映）。
    pub remaining_quantity: i64,
    /// 年末残取得費（円。参考値。端数切上げの影響で残数量 0 なら 0）。
    pub acquisition_cost_remaining: Yen,
}

/// 年分の譲渡所得等の計算結果。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DisposalTaxResult {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// グループごとの明細（一般口座の合算グループ → 口座 ID 昇順 → 銘柄 ID 昇順）。
    pub groups: Vec<DisposalGroup>,
    /// 申告対象の上場株式等に係る譲渡所得等の金額（円。負なら譲渡損失）。
    pub listed_gain: Yen,
    /// 申告対象の一般株式等に係る譲渡所得等の金額（円。V1 は常に 0）。
    pub general_gain: Yen,
    /// 申告対象の源泉徴収税額の合計（円）。
    pub reported_withholding_tax: Yen,
    /// RSU の給与収入に算入する額の年分合計（円、TTM 換算・`yen_amount`）。
    pub rsu_salary_revenue: Yen,
    /// 前提。
    pub assumptions: Vec<String>,
    /// 出典。
    pub sources: Vec<SourceRef>,
    /// 免責文言。
    pub disclaimer: &'static str,
}

/// 取得費の計算単位。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum PoolKey {
    /// 一般口座を口座をまたいで銘柄単位に合算した単位。
    GeneralPooled(i64),
    /// （口座, 銘柄）単位。
    Account(i64, i64),
}

/// 1 グループの進行状態。
struct Pool<'a> {
    key: PoolKey,
    instrument: &'a SecuritiesInstrument,
    held: i64,
    cost: Yen,
    year_event: bool,
    reported: bool,
    reporting: AccountReporting,
    proceeds: Yen,
    acquisition_cost: Yen,
    transfer_fees: Yen,
    gain: Yen,
    withholding_tax: Yen,
}

type Event<'a> = (IsoDate, u8, i64, EventKind<'a>);

#[derive(Clone, Copy)]
enum EventKind<'a> {
    Trade(&'a SecuritiesTransaction),
    Rsu(&'a RsuVest),
    /// 元本払戻金（特別分配金）。非課税で、取得費を減額する。
    SpecialReturn(&'a SecuritiesIncome),
}

/// 年分の譲渡所得等を計算する。
///
/// 年分は `tax_year` で、受渡日（`trade_date`）・権利確定日（`vested_on`）が属する記録を
/// 対象にする。年分以前の取得は取得費・保有数量の計算に使う。年分より後の記録は使わない。
///
/// # Errors
///
/// 未対応年分（[`SecuritiesError::UnsupportedTaxYear`]）、申告区分の重複・未知口座・
/// 申告不要不可（[`SecuritiesError::DuplicateReporting`] /
/// [`SecuritiesError::UnknownAccount`] / [`SecuritiesError::OmitNotAllowed`]）、
/// 入力に無い銘柄（[`SecuritiesError::UnknownInstrument`]）、売り越し
/// （[`SecuritiesError::InsufficientQuantity`]）、金額のオーバーフロー
/// （[`SecuritiesError::Kernel`]）。
pub fn calculate_disposal_tax(
    input: &DisposalTaxInput<'_>,
) -> Result<DisposalTaxResult, SecuritiesError> {
    let rules = disposal_rules(input.tax_year)?;
    let year = input.tax_year.year();
    let accounts = account_map(input.accounts);
    let instruments = instrument_map(input.instruments);
    let reporting = resolve_reporting(&accounts, input.reporting)?;
    let (mut events, rsu_salary_revenue, out_of_year) = collect_events(input, year)?;
    events.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.cmp(&b.2))
    });
    let pools = process_events(&events, year, &accounts, &instruments, &reporting)?;
    let (groups, listed_gain, reported_withholding_tax) = summarize(&pools)?;

    Ok(DisposalTaxResult {
        tax_year: input.tax_year,
        groups,
        listed_gain,
        general_gain: Yen::ZERO,
        reported_withholding_tax,
        rsu_salary_revenue,
        assumptions: build_assumptions(out_of_year, rules),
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

fn resolve_reporting(
    accounts: &HashMap<i64, &SecuritiesAccount>,
    entries: &[(i64, AccountReporting)],
) -> Result<BTreeMap<i64, AccountReporting>, SecuritiesError> {
    let mut reporting: BTreeMap<i64, AccountReporting> = BTreeMap::new();
    for &(account_id, mode) in entries {
        let account = accounts
            .get(&account_id)
            .ok_or(SecuritiesError::UnknownAccount { account_id })?;
        if mode == AccountReporting::Omit && account.kind != AccountKind::SpecifiedWithholding {
            return Err(SecuritiesError::OmitNotAllowed {
                account_id,
                account_kind: account.kind.as_str(),
            });
        }
        if reporting.insert(account_id, mode).is_some() {
            return Err(SecuritiesError::DuplicateReporting { account_id });
        }
    }
    Ok(reporting)
}

/// 計算対象のイベント（年分より後を除く）と、RSU 給与算入額・年分外の件数を返す。
fn collect_events<'a>(
    input: &DisposalTaxInput<'a>,
    year: i32,
) -> Result<(Vec<Event<'a>>, Yen, i64), SecuritiesError> {
    let mut out_of_year = 0_i64;
    let mut events: Vec<Event<'a>> = Vec::new();
    for tx in input.transactions {
        if tx.trade_date.year() > year {
            out_of_year += 1;
            continue;
        }
        events.push((tx.trade_date.clone(), 0, tx.id, EventKind::Trade(tx)));
    }
    let mut rsu_salary_revenue = Yen::ZERO;
    for vest in input.rsu_vests {
        if vest.vested_on.year() > year {
            out_of_year += 1;
            continue;
        }
        if vest.vested_on.year() == year {
            rsu_salary_revenue = rsu_salary_revenue.checked_add(vest.yen_amount)?;
        }
        events.push((vest.vested_on.clone(), 1, vest.id, EventKind::Rsu(vest)));
    }
    for item in input.income {
        if item.kind != IncomeKind::SpecialReturn {
            continue;
        }
        if item.paid_on.year() > year {
            out_of_year += 1;
            continue;
        }
        events.push((
            item.paid_on.clone(),
            2,
            item.id,
            EventKind::SpecialReturn(item),
        ));
    }
    Ok((events, rsu_salary_revenue, out_of_year))
}

fn process_events<'a>(
    events: &[Event<'a>],
    year: i32,
    accounts: &HashMap<i64, &'a SecuritiesAccount>,
    instruments: &HashMap<i64, &'a SecuritiesInstrument>,
    reporting: &BTreeMap<i64, AccountReporting>,
) -> Result<BTreeMap<PoolKey, Pool<'a>>, SecuritiesError> {
    let mut pools: BTreeMap<PoolKey, Pool<'a>> = BTreeMap::new();
    for (date, _, _, kind) in events {
        let in_year = date.year() == year;
        let (account_id, instrument_id) = match kind {
            EventKind::Trade(tx) => (tx.account_id, tx.instrument_id),
            EventKind::Rsu(vest) => (vest.account_id, vest.instrument_id),
            EventKind::SpecialReturn(item) => (item.account_id, item.instrument_id),
        };
        let instrument = *instruments
            .get(&instrument_id)
            .ok_or(SecuritiesError::UnknownInstrument { instrument_id })?;
        let account = accounts
            .get(&account_id)
            .ok_or(SecuritiesError::UnknownAccount { account_id })?;
        let key = if account.kind == AccountKind::General {
            PoolKey::GeneralPooled(instrument_id)
        } else {
            PoolKey::Account(account_id, instrument_id)
        };
        let pool = pools.entry(key).or_insert_with(|| Pool {
            key,
            instrument,
            held: 0,
            cost: Yen::ZERO,
            year_event: false,
            reported: false,
            reporting: AccountReporting::Report,
            proceeds: Yen::ZERO,
            acquisition_cost: Yen::ZERO,
            transfer_fees: Yen::ZERO,
            gain: Yen::ZERO,
            withholding_tax: Yen::ZERO,
        });
        // 申告区分・課税区分は口座から決める（一般口座の合算グループは常に申告対象）。
        let mode = reporting
            .get(&account_id)
            .copied()
            .unwrap_or(AccountReporting::Report);
        let reported = account.kind != AccountKind::Nisa && mode == AccountReporting::Report;
        if in_year {
            pool.year_event = true;
            pool.reported = reported;
            pool.reporting = mode;
        }
        let scope = if in_year {
            TradeScope::InYear { reported }
        } else {
            TradeScope::PriorYear
        };
        match kind {
            EventKind::Trade(tx) => {
                apply_trade(pool, tx, account_id, instrument_id, scope)?;
            }
            EventKind::Rsu(vest) => {
                pool.held = pool
                    .held
                    .checked_add(vest.shares)
                    .ok_or(crate::KernelError::Overflow)?;
                pool.cost = pool.cost.checked_add(vest.yen_cost_amount)?;
            }
            EventKind::SpecialReturn(item) => {
                // 元本払戻金（特別分配金）は非課税で、取得費を減額する（負なら 0）。
                let reduced = pool.cost.checked_sub(item.yen_gross_amount)?;
                pool.cost = if reduced.as_i64() < 0 {
                    Yen::ZERO
                } else {
                    reduced
                };
            }
        }
    }
    Ok(pools)
}

/// 売買イベントが対象年分に属するか。
#[derive(Clone, Copy)]
enum TradeScope {
    /// 対象年より前（取得費・保有数量のみ更新）。
    PriorYear,
    /// 対象年分（損益・源泉徴収税額も集計）。
    InYear {
        /// 申告対象か。
        reported: bool,
    },
}

fn apply_trade(
    pool: &mut Pool<'_>,
    tx: &SecuritiesTransaction,
    account_id: i64,
    instrument_id: i64,
    scope: TradeScope,
) -> Result<(), SecuritiesError> {
    match tx.kind {
        TransactionKind::Buy => {
            pool.held = pool
                .held
                .checked_add(tx.quantity)
                .ok_or(crate::KernelError::Overflow)?;
            pool.cost = pool
                .cost
                .checked_add(tx.yen_gross_amount.checked_add(tx.yen_fee)?)?;
            Ok(())
        }
        TransactionKind::Sell | TransactionKind::Redemption => {
            let Some(held) = pool.held.checked_sub(tx.quantity) else {
                return Err(SecuritiesError::InsufficientQuantity {
                    account_id,
                    instrument_id,
                    requested: tx.quantity,
                    held: pool.held,
                });
            };
            if held < 0 {
                return Err(SecuritiesError::InsufficientQuantity {
                    account_id,
                    instrument_id,
                    requested: tx.quantity,
                    held: pool.held,
                });
            }
            // 1 単位当たり単価は 1 円未満切上げ（措通 37の10・37の11共-14）。
            let unit_cost = crate::mul_div_ceil(pool.cost, 1, pool.held)?;
            let cost_sold = crate::mul_div_floor(unit_cost, tx.quantity, 1)?;
            let remaining_cost = pool.cost.checked_sub(cost_sold)?;
            pool.held = held;
            pool.cost = if remaining_cost.as_i64() < 0 || held == 0 {
                Yen::ZERO
            } else {
                remaining_cost
            };
            if let TradeScope::InYear { reported } = scope {
                // 譲渡損益 = 譲渡価額 − 取得費 − 譲渡費用。
                let gain = tx
                    .yen_gross_amount
                    .checked_sub(cost_sold)?
                    .checked_sub(tx.yen_fee)?;
                pool.proceeds = pool.proceeds.checked_add(tx.yen_gross_amount)?;
                pool.acquisition_cost = pool.acquisition_cost.checked_add(cost_sold)?;
                pool.transfer_fees = pool.transfer_fees.checked_add(tx.yen_fee)?;
                pool.gain = pool.gain.checked_add(gain)?;
                if reported {
                    pool.withholding_tax = pool.withholding_tax.checked_add(tx.withholding_tax)?;
                }
            }
            Ok(())
        }
    }
}

fn summarize(
    pools: &BTreeMap<PoolKey, Pool<'_>>,
) -> Result<(Vec<DisposalGroup>, Yen, Yen), SecuritiesError> {
    let mut groups: Vec<DisposalGroup> = Vec::new();
    let mut listed_gain = Yen::ZERO;
    let mut reported_withholding_tax = Yen::ZERO;
    for pool in pools.values() {
        if !pool.year_event {
            continue;
        }
        let (account_id, reporting) = match pool.key {
            PoolKey::GeneralPooled(_) => (None, AccountReporting::Report),
            PoolKey::Account(account_id, _) => (Some(account_id), pool.reporting),
        };
        let group = DisposalGroup {
            account_id,
            instrument_id: pool.instrument.id,
            kind: pool.instrument.kind,
            reporting,
            reported: pool.reported,
            proceeds: pool.proceeds,
            acquisition_cost: pool.acquisition_cost,
            transfer_fees: pool.transfer_fees,
            gain: pool.gain,
            withholding_tax: pool.withholding_tax,
            remaining_quantity: pool.held,
            acquisition_cost_remaining: pool.cost,
        };
        if group.reported {
            listed_gain = listed_gain.checked_add(group.gain)?;
            reported_withholding_tax =
                reported_withholding_tax.checked_add(group.withholding_tax)?;
        }
        groups.push(group);
    }
    groups.sort_by(|a, b| {
        (
            a.account_id.is_none(),
            a.account_id.unwrap_or_default(),
            a.instrument_id,
        )
            .cmp(&(
                b.account_id.is_none(),
                b.account_id.unwrap_or_default(),
                b.instrument_id,
            ))
    });
    Ok((groups, listed_gain, reported_withholding_tax))
}

fn build_assumptions(out_of_year: i64, rules: DisposalRules) -> Vec<String> {
    vec![
        format!(
            "年分外の記録 {out_of_year} 件は計算対象外（年分より後の記録は無視、年分以前の取得は取得費の計算に使用）"
        ),
        format!("{}の上場株式等のみ対象", rules.label()),
        "NISA 口座の譲渡は非課税として申告対象外（取得費は計算するが損益・源泉徴収税額は 0）"
            .to_owned(),
        "特定口座（源泉徴収あり）で申告不要を指定した口座は譲渡所得等・源泉徴収税額とも申告対象外"
            .to_owned(),
        "取得費は総平均法に準ずる方法（1 単位当たり単価は 1 円未満切上げ、買付手数料は取得価額に算入、売却手数料は控除）"
            .to_owned(),
        "一般株式等（非上場株式）は含まない（general_gain は 0）".to_owned(),
        "税額計算（20.315%）・損益通算・3 年繰越控除・外国税額控除・申告書欄マッピングは含まない"
            .to_owned(),
    ]
}

#[cfg(test)]
mod tests {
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            let error = calculate_disposal_tax(&input(&accounts, &instruments, &[], &[], &entry))
                .unwrap_err();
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
        let error = calculate_disposal_tax(&input(&accounts, &instruments, &[], &[], &duplicated))
            .unwrap_err();
        assert_eq!(error, SecuritiesError::DuplicateReporting { account_id: 1 });

        let unknown = [(99, AccountReporting::Report)];
        let error = calculate_disposal_tax(&input(&accounts, &instruments, &[], &[], &unknown))
            .unwrap_err();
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
        let error =
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
            calculate_disposal_tax(&input(&accounts, &instruments, &transactions, &[], &[]))
                .unwrap();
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
}
