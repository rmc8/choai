use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::ledger::validation::validate_journal_fields;
use crate::ledger::{
    Account, FiscalYear, Journal, NewJournal, OpeningBalance, Side, balance_sheet,
    compute_content_hash, fiscal_year_of, trial_balance,
};

/// 帳簿整合の検査コード。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum VerifyCode {
    /// 仕訳の明細が 2 行未満。
    JournalInsufficientLines,
    /// 仕訳の借方合計と貸方合計が一致しない。
    JournalUnbalanced,
    /// 仕訳明細の金額が正でない。
    JournalNonPositiveAmount,
    /// 仕訳明細の勘定科目が存在しない。
    JournalUnknownAccount,
    /// 仕訳の会計年度が日付の暦年と一致しない。
    JournalFiscalYearMismatch,
    /// 仕訳の会計年度が `fiscal_years` に存在しない。
    JournalFiscalYearMissing,
    /// 仕訳の摘要・取引先・出所が制約を満たさない。
    JournalInvalidField,
    /// 保存された `content_hash` が再計算と一致しない。
    JournalHashMismatch,
    /// 複数の仕訳で `content_hash` が重複している。
    DuplicateContentHash,
    /// 親仕訳の無い明細行がある。
    OrphanJournalLine,
    /// 期首残高の金額が正でない。
    OpeningNonPositiveAmount,
    /// 期首残高の勘定科目が存在しない。
    OpeningUnknownAccount,
    /// 期首残高の会計年度が `fiscal_years` に存在しない。
    OpeningFiscalYearMissing,
    /// 同一年度の期首残高の貸借合計が一致しない。
    OpeningUnbalanced,
    /// 年度の残高試算表の貸借合計が一致しない。
    TrialBalanceUnbalanced,
    /// 年度の貸借対照表の資産と負債・純資産・当期純利益が一致しない。
    BalanceSheetUnbalanced,
    /// 固定資産の名称・取得価額・耐用年数・日付・区分・少額要件が不正。
    AssetInvalidField,
    /// 固定資産の勘定科目が存在しない。
    AssetUnknownAccount,
    /// 固定資産の勘定科目の区分が期待と異なる。
    AssetAccountCategory,
    /// 資産区分・取得日に対して償却方法が選べない。
    AssetMethodNotAllowed,
    /// 少額資産・少額特例の要件を満たさない。
    AssetPolicyNotAllowed,
    /// 同一業務供用年の少額特例の合計が 3,000,000 円を超える。
    AssetSmallSpecialLimitExceeded,
    /// 記帳済みの償却費が再計算と一致しない。
    DepreciationMismatch,
    /// 記帳済みの償却費に仕訳が紐づいていない。
    DepreciationJournalMissing,
    /// 償却エントリの年度が会計年度に存在しない。
    DepreciationUnknownFiscalYear,
    /// 累計償却費が上限を超えている。
    DepreciationOverDepreciated,
    /// 資産の無い償却エントリがある。
    DepreciationOrphan,
    /// 証券台帳のフィールドが制約を満たさない。
    SecuritiesInvalidField,
    /// 証券台帳の記録が参照する口座が存在しない。
    SecuritiesUnknownAccount,
    /// 証券台帳の記録が参照する銘柄が存在しない。
    SecuritiesUnknownInstrument,
    /// 証券台帳の記録の通貨が銘柄の通貨と一致しない。
    SecuritiesCurrencyMismatch,
    /// 証券台帳の保存済み円換算額が再計算と一致しない。
    SecuritiesYenMismatch,
    /// 収益区分が銘柄区分に許されない。
    SecuritiesIncomeKindNotAllowed,
    /// 口座区分と記録の組合せでは源泉徴収税額を指定できない。
    SecuritiesWithholdingNotAllowed,
    /// 外国源泉税が外国上場株式等以外に指定されている。
    SecuritiesForeignTaxNotAllowed,
    /// 外国源泉税が元通貨額を超えている。
    SecuritiesForeignTaxExceedsGross,
    /// RSU を上場株式等以外の銘柄で記録している。
    SecuritiesRsuInstrumentNotAllowed,
    /// 証券台帳の記録のレート種別が記録種別に許されない。
    SecuritiesRateKindMismatch,
    /// 外貨建ての証券取引に約定日がない。
    SecuritiesContractDateMissing,
    /// 証券取引の約定日が受渡日より後。
    SecuritiesContractDateAfterTradeDate,
    /// 外貨建ての RSU に取得費の為替レートがない。
    SecuritiesRsuCostRateMissing,
    /// RSU の保存済み取得費（円）が再計算と一致しない。
    SecuritiesRsuCostYenMismatch,
    /// 繰越損失の残高が不正（年分範囲外・金額が正でない）。
    SecuritiesCarryoverInvalid,
    /// 繰越損失の残高が 3 年を超えて残っている。
    SecuritiesCarryoverExpired,
    /// 証券台帳の記録のレートが `fx_rates` に存在しない。
    SecuritiesRateMissing,
    /// 証券台帳の記録のレートの値が `fx_rates` と一致しない。
    SecuritiesRateMismatch,
    /// 監査ログの内容が `action` と整合しない。
    AuditInvalid,
    /// 監査ログの追記専用トリガーが存在しない。
    AuditTriggerMissing,
    /// `SQLite` の `integrity_check` が `ok` 以外。
    IntegrityCheck,
    /// `SQLite` の外部キー違反がある。
    ForeignKeyViolation,
}

impl VerifyCode {
    /// `JSON` / 出力用の `snake_case` 文字列。
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::JournalInsufficientLines => "journal_insufficient_lines",
            Self::JournalUnbalanced => "journal_unbalanced",
            Self::JournalNonPositiveAmount => "journal_non_positive_amount",
            Self::JournalUnknownAccount => "journal_unknown_account",
            Self::JournalFiscalYearMismatch => "journal_fiscal_year_mismatch",
            Self::JournalFiscalYearMissing => "journal_fiscal_year_missing",
            Self::JournalInvalidField => "journal_invalid_field",
            Self::JournalHashMismatch => "journal_hash_mismatch",
            Self::DuplicateContentHash => "duplicate_content_hash",
            Self::OrphanJournalLine => "orphan_journal_line",
            Self::OpeningNonPositiveAmount => "opening_non_positive_amount",
            Self::OpeningUnknownAccount => "opening_unknown_account",
            Self::OpeningFiscalYearMissing => "opening_fiscal_year_missing",
            Self::OpeningUnbalanced => "opening_unbalanced",
            Self::TrialBalanceUnbalanced => "trial_balance_unbalanced",
            Self::BalanceSheetUnbalanced => "balance_sheet_unbalanced",
            Self::AssetInvalidField => "asset_invalid_field",
            Self::AssetUnknownAccount => "asset_unknown_account",
            Self::AssetAccountCategory => "asset_account_category",
            Self::AssetMethodNotAllowed => "asset_method_not_allowed",
            Self::AssetPolicyNotAllowed => "asset_policy_not_allowed",
            Self::AssetSmallSpecialLimitExceeded => "asset_small_special_limit_exceeded",
            Self::DepreciationMismatch => "depreciation_mismatch",
            Self::DepreciationJournalMissing => "depreciation_journal_missing",
            Self::DepreciationUnknownFiscalYear => "depreciation_unknown_fiscal_year",
            Self::DepreciationOverDepreciated => "depreciation_over_depreciated",
            Self::DepreciationOrphan => "depreciation_orphan",
            Self::SecuritiesInvalidField => "securities_invalid_field",
            Self::SecuritiesUnknownAccount => "securities_unknown_account",
            Self::SecuritiesUnknownInstrument => "securities_unknown_instrument",
            Self::SecuritiesCurrencyMismatch => "securities_currency_mismatch",
            Self::SecuritiesYenMismatch => "securities_yen_mismatch",
            Self::SecuritiesIncomeKindNotAllowed => "securities_income_kind_not_allowed",
            Self::SecuritiesWithholdingNotAllowed => "securities_withholding_not_allowed",
            Self::SecuritiesForeignTaxNotAllowed => "securities_foreign_tax_not_allowed",
            Self::SecuritiesForeignTaxExceedsGross => "securities_foreign_tax_exceeds_gross",
            Self::SecuritiesRsuInstrumentNotAllowed => "securities_rsu_instrument_not_allowed",
            Self::SecuritiesRateKindMismatch => "securities_rate_kind_mismatch",
            Self::SecuritiesContractDateMissing => "securities_contract_date_missing",
            Self::SecuritiesContractDateAfterTradeDate => {
                "securities_contract_date_after_trade_date"
            }
            Self::SecuritiesRsuCostRateMissing => "securities_rsu_cost_rate_missing",
            Self::SecuritiesRsuCostYenMismatch => "securities_rsu_cost_yen_mismatch",
            Self::SecuritiesCarryoverInvalid => "securities_carryover_invalid",
            Self::SecuritiesCarryoverExpired => "securities_carryover_expired",
            Self::SecuritiesRateMissing => "securities_rate_missing",
            Self::SecuritiesRateMismatch => "securities_rate_mismatch",
            Self::AuditInvalid => "audit_invalid",
            Self::AuditTriggerMissing => "audit_trigger_missing",
            Self::IntegrityCheck => "integrity_check",
            Self::ForeignKeyViolation => "foreign_key_violation",
        }
    }
}

/// 検査で見つかった 1 件の問題。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyIssue {
    /// 検査コード。
    pub code: VerifyCode,
    /// 対象の識別子（例: `journal:12`, `fiscal_year:2025`, `audit:3`）。
    pub subject: String,
    /// 日本語の説明。
    pub message: String,
}

/// 検査結果。`issues` が空なら問題なし。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationReport {
    /// 見つかった問題（順序は決定的）。
    pub issues: Vec<VerifyIssue>,
}

impl VerificationReport {
    /// 問題が 0 件か。
    #[must_use]
    pub fn is_ok(&self) -> bool {
        self.issues.is_empty()
    }
}

/// DB に依存しない検査。全年度・全科目・全仕訳を受け取る。
///
/// 仕訳単位（行数・金額・科目・貸借・年度整合・ハッシュ）、重複ハッシュ、
/// 期首残高（金額・科目・年度・貸借）、年度ごとの試算表・BS の恒等式を検査する。
#[must_use]
pub fn verify_records(
    accounts: &[Account],
    fiscal_years: &[FiscalYear],
    openings: &[OpeningBalance],
    journals: &[Journal],
) -> Vec<VerifyIssue> {
    let mut issues = Vec::new();
    verify_openings(accounts, fiscal_years, openings, &mut issues);
    verify_journals(accounts, fiscal_years, journals, &mut issues);
    verify_reports(accounts, fiscal_years, openings, journals, &mut issues);
    issues
}

fn issue(code: VerifyCode, subject: impl Into<String>, message: impl Into<String>) -> VerifyIssue {
    VerifyIssue {
        code,
        subject: subject.into(),
        message: message.into(),
    }
}

fn account_codes(accounts: &[Account]) -> HashSet<&str> {
    accounts.iter().map(|a| a.code.as_str()).collect()
}

fn fiscal_year_set(fiscal_years: &[FiscalYear]) -> HashSet<i32> {
    fiscal_years.iter().map(|f| f.year.year()).collect()
}

fn verify_openings(
    accounts: &[Account],
    fiscal_years: &[FiscalYear],
    openings: &[OpeningBalance],
    issues: &mut Vec<VerifyIssue>,
) {
    let accounts = account_codes(accounts);
    let years = fiscal_year_set(fiscal_years);
    let mut totals: BTreeMap<i32, (i128, i128)> = BTreeMap::new();
    for balance in openings {
        let year = balance.fiscal_year.year();
        let subject = format!("fiscal_year:{year}:{}", balance.account_code);
        if balance.amount.as_i64() <= 0 {
            issues.push(issue(
                VerifyCode::OpeningNonPositiveAmount,
                subject.clone(),
                format!(
                    "期首残高の金額が正ではありません: {}",
                    balance.amount.as_i64()
                ),
            ));
        }
        if !accounts.contains(balance.account_code.as_str()) {
            issues.push(issue(
                VerifyCode::OpeningUnknownAccount,
                subject.clone(),
                format!("期首残高の勘定科目が存在しません: {}", balance.account_code),
            ));
        }
        if !years.contains(&year) {
            issues.push(issue(
                VerifyCode::OpeningFiscalYearMissing,
                subject,
                format!("期首残高の会計年度が存在しません: {year}"),
            ));
        }
        let entry = totals.entry(year).or_insert((0, 0));
        let amount = i128::from(balance.amount.as_i64());
        match balance.side {
            Side::Debit => entry.0 += amount,
            Side::Credit => entry.1 += amount,
        }
    }
    for (year, (debit, credit)) in totals {
        if debit != credit {
            issues.push(issue(
                VerifyCode::OpeningUnbalanced,
                format!("fiscal_year:{year}"),
                format!("期首残高の貸借が一致しません: 借方 {debit} 円、貸方 {credit} 円"),
            ));
        }
    }
}

fn verify_journals(
    accounts: &[Account],
    fiscal_years: &[FiscalYear],
    journals: &[Journal],
    issues: &mut Vec<VerifyIssue>,
) {
    let accounts = account_codes(accounts);
    let years = fiscal_year_set(fiscal_years);
    let mut seen_hashes: HashMap<&str, i64> = HashMap::new();
    for journal in journals {
        let subject = format!("journal:{}", journal.id);
        verify_journal_lines(journal, &accounts, &subject, issues);
        verify_journal_meta(journal, &years, &subject, issues);
        if let Some(first_id) = seen_hashes.insert(journal.content_hash.as_str(), journal.id) {
            issues.push(issue(
                VerifyCode::DuplicateContentHash,
                subject,
                format!(
                    "content_hash が仕訳 {first_id} と重複しています: {}",
                    journal.content_hash
                ),
            ));
        }
    }
}

fn verify_journal_lines(
    journal: &Journal,
    accounts: &HashSet<&str>,
    subject: &str,
    issues: &mut Vec<VerifyIssue>,
) {
    if journal.lines.len() < 2 {
        issues.push(issue(
            VerifyCode::JournalInsufficientLines,
            subject.to_owned(),
            format!("仕訳の明細が 2 行未満です: {} 行", journal.lines.len()),
        ));
    }
    let mut debit = 0_i128;
    let mut credit = 0_i128;
    for (index, line) in journal.lines.iter().enumerate() {
        if line.amount.as_i64() <= 0 {
            issues.push(issue(
                VerifyCode::JournalNonPositiveAmount,
                subject.to_owned(),
                format!(
                    "{} 行目の金額が正ではありません: {}",
                    index + 1,
                    line.amount.as_i64()
                ),
            ));
        }
        if !accounts.contains(line.account_code.as_str()) {
            issues.push(issue(
                VerifyCode::JournalUnknownAccount,
                subject.to_owned(),
                format!(
                    "{} 行目の勘定科目が存在しません: {}",
                    index + 1,
                    line.account_code
                ),
            ));
        }
        let amount = i128::from(line.amount.as_i64());
        match line.side {
            Side::Debit => debit += amount,
            Side::Credit => credit += amount,
        }
    }
    if debit != credit {
        issues.push(issue(
            VerifyCode::JournalUnbalanced,
            subject.to_owned(),
            format!("仕訳の貸借が一致しません: 借方 {debit} 円、貸方 {credit} 円"),
        ));
    }
}

fn verify_journal_meta(
    journal: &Journal,
    years: &HashSet<i32>,
    subject: &str,
    issues: &mut Vec<VerifyIssue>,
) {
    match fiscal_year_of(&journal.date) {
        Ok(computed) if computed != journal.fiscal_year => issues.push(issue(
            VerifyCode::JournalFiscalYearMismatch,
            subject.to_owned(),
            format!(
                "仕訳の会計年度 {} が日付の暦年 {} と一致しません",
                journal.fiscal_year.year(),
                computed.year()
            ),
        )),
        Ok(_) => {}
        Err(err) => issues.push(issue(
            VerifyCode::JournalInvalidField,
            subject.to_owned(),
            err.to_string(),
        )),
    }
    if !years.contains(&journal.fiscal_year.year()) {
        issues.push(issue(
            VerifyCode::JournalFiscalYearMissing,
            subject.to_owned(),
            format!(
                "仕訳の会計年度が存在しません: {}",
                journal.fiscal_year.year()
            ),
        ));
    }
    if let Err(err) = validate_journal_fields(
        &journal.description,
        journal.counterparty.as_deref(),
        &journal.source,
    ) {
        issues.push(issue(
            VerifyCode::JournalInvalidField,
            subject.to_owned(),
            err.to_string(),
        ));
    }
    let recomputed = compute_content_hash(&NewJournal {
        date: journal.date.clone(),
        description: journal.description.clone(),
        counterparty: journal.counterparty.clone(),
        source: journal.source.clone(),
        lines: journal.lines.clone(),
    });
    if recomputed != journal.content_hash {
        issues.push(issue(
            VerifyCode::JournalHashMismatch,
            subject.to_owned(),
            format!(
                "保存された content_hash が再計算と一致しません: 保存 {}、再計算 {recomputed}",
                journal.content_hash
            ),
        ));
    }
}

fn verify_reports(
    accounts: &[Account],
    fiscal_years: &[FiscalYear],
    openings: &[OpeningBalance],
    journals: &[Journal],
    issues: &mut Vec<VerifyIssue>,
) {
    let years: BTreeSet<i32> = fiscal_years.iter().map(|f| f.year.year()).collect();
    for year in years {
        let opening_year: Vec<OpeningBalance> = openings
            .iter()
            .filter(|b| b.fiscal_year.year() == year)
            .cloned()
            .collect();
        let journal_year: Vec<Journal> = journals
            .iter()
            .filter(|j| j.fiscal_year.year() == year)
            .cloned()
            .collect();
        let subject = format!("fiscal_year:{year}");
        if let Ok(tb) = trial_balance(accounts, &opening_year, &journal_year) {
            if !tb.is_balanced() {
                issues.push(issue(
                    VerifyCode::TrialBalanceUnbalanced,
                    subject.clone(),
                    format!(
                        "残高試算表の貸借が一致しません: 借方 {} 円、貸方 {} 円",
                        tb.total_debit.as_i64(),
                        tb.total_credit.as_i64()
                    ),
                ));
            }
        }
        if let Ok(bs) = balance_sheet(accounts, &opening_year, &journal_year) {
            if bs.total_assets != bs.total_liabilities_and_equity {
                issues.push(issue(
                    VerifyCode::BalanceSheetUnbalanced,
                    subject,
                    format!(
                        "貸借対照表が一致しません: 資産 {} 円、負債・純資産・当期純利益 {} 円",
                        bs.total_assets.as_i64(),
                        bs.total_liabilities_and_equity.as_i64()
                    ),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{
        AccountCategory, FiscalYearStatus, JournalLine, TaxCategory, compute_content_hash,
    };
    use crate::{IsoDate, TaxYear, Yen};

    fn accounts() -> Vec<Account> {
        vec![
            Account::new("1001", "現金", AccountCategory::Asset).unwrap(),
            Account::new("4001", "売上", AccountCategory::Revenue).unwrap(),
        ]
    }

    fn fiscal_years() -> Vec<FiscalYear> {
        vec![FiscalYear::new(
            TaxYear::new(2025).unwrap(),
            FiscalYearStatus::Open,
        )]
    }

    fn valid_journal(id: i64, amount: i64) -> Journal {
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
        let date = IsoDate::new("2025-03-01").unwrap();
        let new = NewJournal {
            date: date.clone(),
            description: "売上".to_owned(),
            counterparty: None,
            source: "test".to_owned(),
            lines: lines.clone(),
        };
        Journal {
            id,
            fiscal_year: TaxYear::new(2025).unwrap(),
            date,
            description: "売上".to_owned(),
            counterparty: None,
            source: "test".to_owned(),
            content_hash: compute_content_hash(&new),
            lines,
        }
    }

    #[test]
    fn valid_data_has_no_issues() {
        let issues = verify_records(
            &accounts(),
            &fiscal_years(),
            &[],
            &[valid_journal(1, 50_000)],
        );
        assert!(issues.is_empty(), "{issues:?}");
    }

    #[test]
    fn detects_line_and_balance_issues() {
        let mut bad = valid_journal(1, 50_000);
        bad.lines[0].amount = Yen::new(40_000);
        let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
        let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&VerifyCode::JournalUnbalanced));
        assert!(codes.contains(&VerifyCode::JournalHashMismatch));
        assert!(codes.contains(&VerifyCode::TrialBalanceUnbalanced));

        let mut few = valid_journal(1, 50_000);
        few.lines.truncate(1);
        let issues = verify_records(&accounts(), &fiscal_years(), &[], &[few]);
        assert!(
            issues
                .iter()
                .any(|i| i.code == VerifyCode::JournalInsufficientLines)
        );
    }

    #[test]
    fn detects_non_positive_and_unknown_account() {
        let mut bad = valid_journal(1, 50_000);
        bad.lines[0].amount = Yen::ZERO;
        bad.lines[0].account_code = "9999".to_owned();
        let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
        let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&VerifyCode::JournalNonPositiveAmount));
        assert!(codes.contains(&VerifyCode::JournalUnknownAccount));
    }

    #[test]
    fn detects_fiscal_year_and_field_issues() {
        let mut bad = valid_journal(1, 50_000);
        bad.fiscal_year = TaxYear::new(2026).unwrap();
        bad.description = "  ".to_owned();
        let issues = verify_records(&accounts(), &fiscal_years(), &[], &[bad]);
        let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&VerifyCode::JournalFiscalYearMismatch));
        assert!(codes.contains(&VerifyCode::JournalFiscalYearMissing));
        assert!(codes.contains(&VerifyCode::JournalInvalidField));
    }

    #[test]
    fn detects_duplicate_hash() {
        let a = valid_journal(1, 50_000);
        let b = valid_journal(2, 50_000);
        let issues = verify_records(&accounts(), &fiscal_years(), &[], &[a, b]);
        assert!(
            issues
                .iter()
                .any(|i| i.code == VerifyCode::DuplicateContentHash)
        );
    }

    #[test]
    fn detects_opening_issues() {
        let openings = [
            OpeningBalance {
                fiscal_year: TaxYear::new(2025).unwrap(),
                account_code: "1001".to_owned(),
                side: Side::Debit,
                amount: Yen::new(100),
            },
            OpeningBalance {
                fiscal_year: TaxYear::new(2025).unwrap(),
                account_code: "9999".to_owned(),
                side: Side::Credit,
                amount: Yen::ZERO,
            },
        ];
        let issues = verify_records(&accounts(), &fiscal_years(), &openings, &[]);
        let codes: Vec<VerifyCode> = issues.iter().map(|i| i.code).collect();
        assert!(codes.contains(&VerifyCode::OpeningUnknownAccount));
        assert!(codes.contains(&VerifyCode::OpeningNonPositiveAmount));
        assert!(codes.contains(&VerifyCode::OpeningUnbalanced));

        let mut other_year = openings[0].clone();
        other_year.fiscal_year = TaxYear::new(2024).unwrap();
        let issues = verify_records(&accounts(), &fiscal_years(), &[other_year], &[]);
        assert!(
            issues
                .iter()
                .any(|i| i.code == VerifyCode::OpeningFiscalYearMissing)
        );
    }
}
