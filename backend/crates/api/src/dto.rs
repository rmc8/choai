//! HTTP のリクエスト・レスポンス DTO とドメイン型の変換。

use choai_core::{
    Account, AccountBalanceRow, AccountCategory, BalanceSheet, FiscalYear, FiscalYearStatus,
    GeneralLedger, GeneralLedgerEntry, Journal, JournalBook, JournalLine, NewJournal,
    OpeningBalance, ProfitAndLoss, Side, TaxCategory, TaxYear, TrialBalance, TrialBalanceRow, Yen,
};
use choai_store::AuditLogRow;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 会計年度の状態（`"open"` / `"closed"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FiscalYearStatusDto {
    /// 書き込み可能。
    Open,
    /// 書き込み不可。
    Closed,
}

impl From<FiscalYearStatusDto> for FiscalYearStatus {
    fn from(value: FiscalYearStatusDto) -> Self {
        match value {
            FiscalYearStatusDto::Open => Self::Open,
            FiscalYearStatusDto::Closed => Self::Closed,
        }
    }
}

impl From<FiscalYearStatus> for FiscalYearStatusDto {
    fn from(value: FiscalYearStatus) -> Self {
        match value {
            FiscalYearStatus::Open => Self::Open,
            _ => Self::Closed,
        }
    }
}

/// 勘定科目区分（`"asset"` / `"liability"` / `"equity"` / `"revenue"` / `"expense"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum AccountCategoryDto {
    /// 資産。
    Asset,
    /// 負債。
    Liability,
    /// 純資産。
    Equity,
    /// 収益。
    Revenue,
    /// 費用。
    Expense,
}

impl From<AccountCategoryDto> for AccountCategory {
    fn from(value: AccountCategoryDto) -> Self {
        match value {
            AccountCategoryDto::Asset => Self::Asset,
            AccountCategoryDto::Liability => Self::Liability,
            AccountCategoryDto::Equity => Self::Equity,
            AccountCategoryDto::Revenue => Self::Revenue,
            AccountCategoryDto::Expense => Self::Expense,
        }
    }
}

impl From<AccountCategory> for AccountCategoryDto {
    fn from(value: AccountCategory) -> Self {
        match value {
            AccountCategory::Asset => Self::Asset,
            AccountCategory::Liability => Self::Liability,
            AccountCategory::Equity => Self::Equity,
            AccountCategory::Revenue => Self::Revenue,
            _ => Self::Expense,
        }
    }
}

/// 貸借の向き（`"debit"` / `"credit"`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum SideDto {
    /// 借方。
    Debit,
    /// 貸方。
    Credit,
}

impl From<SideDto> for Side {
    fn from(value: SideDto) -> Self {
        match value {
            SideDto::Debit => Self::Debit,
            SideDto::Credit => Self::Credit,
        }
    }
}

impl From<Side> for SideDto {
    fn from(value: Side) -> Self {
        match value {
            Side::Debit => Self::Debit,
            _ => Self::Credit,
        }
    }
}

/// 消費税区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum TaxCategoryDto {
    /// 不課税・対象外。
    OutOfScope,
    /// 非課税。
    Exempt,
    /// 課税売上（10%）。
    TaxableSale10,
    /// 課税売上（軽減 8%）。
    TaxableSale8,
    /// 課税仕入（10%）。
    TaxablePurchase10,
    /// 課税仕入（軽減 8%）。
    TaxablePurchase8,
}

impl From<TaxCategoryDto> for TaxCategory {
    fn from(value: TaxCategoryDto) -> Self {
        match value {
            TaxCategoryDto::OutOfScope => Self::OutOfScope,
            TaxCategoryDto::Exempt => Self::Exempt,
            TaxCategoryDto::TaxableSale10 => Self::TaxableSale10,
            TaxCategoryDto::TaxableSale8 => Self::TaxableSale8,
            TaxCategoryDto::TaxablePurchase10 => Self::TaxablePurchase10,
            TaxCategoryDto::TaxablePurchase8 => Self::TaxablePurchase8,
        }
    }
}

impl From<TaxCategory> for TaxCategoryDto {
    fn from(value: TaxCategory) -> Self {
        match value {
            TaxCategory::Exempt => Self::Exempt,
            TaxCategory::TaxableSale10 => Self::TaxableSale10,
            TaxCategory::TaxableSale8 => Self::TaxableSale8,
            TaxCategory::TaxablePurchase10 => Self::TaxablePurchase10,
            TaxCategory::TaxablePurchase8 => Self::TaxablePurchase8,
            _ => Self::OutOfScope,
        }
    }
}

/// 会計年度の作成リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFiscalYear {
    /// 西暦年（1〜9999）。
    pub year: i32,
}

/// 会計年度の状態更新リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateFiscalYear {
    /// 新しい状態。
    pub status: FiscalYearStatusDto,
}

/// 会計年度のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FiscalYearDto {
    /// 西暦年。
    pub year: i32,
    /// 状態。
    pub status: FiscalYearStatusDto,
}

impl From<FiscalYear> for FiscalYearDto {
    fn from(value: FiscalYear) -> Self {
        Self {
            year: value.year.year(),
            status: value.status.into(),
        }
    }
}

/// 勘定科目の作成リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateAccount {
    /// 勘定科目コード。
    pub code: String,
    /// 勘定科目名。
    pub name: String,
    /// 区分。
    pub category: AccountCategoryDto,
}

/// 勘定科目名の変更リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateAccount {
    /// 新しい勘定科目名。
    pub name: String,
}

/// 勘定科目のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountDto {
    /// コード。
    pub code: String,
    /// 名前。
    pub name: String,
    /// 区分。
    pub category: AccountCategoryDto,
}

impl From<Account> for AccountDto {
    fn from(value: Account) -> Self {
        Self {
            code: value.code,
            name: value.name,
            category: value.category.into(),
        }
    }
}

/// 仕訳明細の入力。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalLineInput {
    /// 借方か貸方か。
    pub side: SideDto,
    /// 勘定科目コード。
    pub account_code: String,
    /// 金額（円。正の整数）。
    pub amount: i64,
    /// 消費税区分。
    pub tax_category: TaxCategoryDto,
}

/// 仕訳の作成リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateJournal {
    /// 取引日（`YYYY-MM-DD`）。
    pub date: String,
    /// 摘要。
    pub description: String,
    /// 取引先（任意）。
    pub counterparty: Option<String>,
    /// 出所・由来。
    pub source: String,
    /// 明細（2 行以上、貸借一致）。
    pub lines: Vec<JournalLineInput>,
}

/// 仕訳の更新リクエスト。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateJournal {
    /// 取引日（`YYYY-MM-DD`）。
    pub date: String,
    /// 摘要。
    pub description: String,
    /// 取引先（任意）。
    pub counterparty: Option<String>,
    /// 出所・由来。
    pub source: String,
    /// 明細（2 行以上、貸借一致）。
    pub lines: Vec<JournalLineInput>,
    /// 訂正理由（任意）。
    #[serde(default)]
    pub reason: Option<String>,
}

/// 仕訳明細のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JournalLineDto {
    /// 借方か貸方か。
    pub side: SideDto,
    /// 勘定科目コード。
    pub account_code: String,
    /// 金額（円）。
    pub amount: i64,
    /// 消費税区分。
    pub tax_category: TaxCategoryDto,
}

impl From<JournalLine> for JournalLineDto {
    fn from(value: JournalLine) -> Self {
        Self {
            side: value.side.into(),
            account_code: value.account_code,
            amount: value.amount.as_i64(),
            tax_category: value.tax_category.into(),
        }
    }
}

/// 仕訳のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JournalDto {
    /// 仕訳 ID。
    pub id: i64,
    /// 会計年度。
    pub fiscal_year: i32,
    /// 取引日（`YYYY-MM-DD`）。
    pub date: String,
    /// 摘要。
    pub description: String,
    /// 取引先。
    pub counterparty: Option<String>,
    /// 出所・由来。
    pub source: String,
    /// 正規化内容の `SHA-256`。
    pub content_hash: String,
    /// 明細。
    pub lines: Vec<JournalLineDto>,
}

impl From<Journal> for JournalDto {
    fn from(value: Journal) -> Self {
        Self {
            id: value.id,
            fiscal_year: value.fiscal_year.year(),
            date: value.date.as_str().to_owned(),
            description: value.description,
            counterparty: value.counterparty,
            source: value.source,
            content_hash: value.content_hash,
            lines: value.lines.into_iter().map(Into::into).collect(),
        }
    }
}

/// 監査ログのレスポンス。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AuditLogDto {
    /// 行 ID。
    pub id: i64,
    /// 対象の仕訳 ID。
    pub journal_id: i64,
    /// 操作（`"update"` / `"delete"`）。
    pub action: String,
    /// 変更前のスナップショット。
    pub before: Value,
    /// 変更後のスナップショット。
    pub after: Value,
    /// 理由。
    pub reason: Option<String>,
    /// 追記時刻。
    pub created_at: String,
}

impl TryFrom<AuditLogRow> for AuditLogDto {
    type Error = serde_json::Error;

    fn try_from(value: AuditLogRow) -> Result<Self, Self::Error> {
        let before: Value = serde_json::from_str(&value.before_json)?;
        let after: Value = serde_json::from_str(&value.after_json)?;
        let action = serde_json::to_value(value.action)?
            .as_str()
            .unwrap_or("unknown")
            .to_owned();
        Ok(Self {
            id: value.id,
            journal_id: value.journal_id,
            action,
            before,
            after,
            reason: value.reason,
            created_at: value.occurred_at,
        })
    }
}

/// 期首残高のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OpeningBalanceDto {
    /// 会計年度。
    pub fiscal_year: i32,
    /// 勘定科目コード。
    pub account_code: String,
    /// 借方か貸方か。
    pub side: SideDto,
    /// 金額（円）。
    pub amount: i64,
}

impl From<OpeningBalance> for OpeningBalanceDto {
    fn from(value: OpeningBalance) -> Self {
        Self {
            fiscal_year: value.fiscal_year.year(),
            account_code: value.account_code,
            side: value.side.into(),
            amount: value.amount.as_i64(),
        }
    }
}

/// 残高試算表の 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrialBalanceRowDto {
    /// 勘定科目。
    pub account: AccountDto,
    /// 期首借方残高。
    pub opening_debit: i64,
    /// 期首貸方残高。
    pub opening_credit: i64,
    /// 当期借方合計。
    pub period_debit: i64,
    /// 当期貸方合計。
    pub period_credit: i64,
    /// 期末借方残高。
    pub closing_debit: i64,
    /// 期末貸方残高。
    pub closing_credit: i64,
}

impl From<TrialBalanceRow> for TrialBalanceRowDto {
    fn from(value: TrialBalanceRow) -> Self {
        Self {
            account: value.account.into(),
            opening_debit: value.opening_debit.as_i64(),
            opening_credit: value.opening_credit.as_i64(),
            period_debit: value.period_debit.as_i64(),
            period_credit: value.period_credit.as_i64(),
            closing_debit: value.closing_debit.as_i64(),
            closing_credit: value.closing_credit.as_i64(),
        }
    }
}

/// 残高試算表のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrialBalanceDto {
    /// 行（科目コード昇順）。
    pub rows: Vec<TrialBalanceRowDto>,
    /// 期末借方残高の合計。
    pub total_debit: i64,
    /// 期末貸方残高の合計。
    pub total_credit: i64,
}

impl From<TrialBalance> for TrialBalanceDto {
    fn from(value: TrialBalance) -> Self {
        Self {
            rows: value.rows.into_iter().map(Into::into).collect(),
            total_debit: value.total_debit.as_i64(),
            total_credit: value.total_credit.as_i64(),
        }
    }
}

/// 損益計算書・貸借対照表の 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountBalanceDto {
    /// 勘定科目。
    pub account: AccountDto,
    /// 残高（円）。
    pub amount: i64,
}

impl From<AccountBalanceRow> for AccountBalanceDto {
    fn from(value: AccountBalanceRow) -> Self {
        Self {
            account: value.account.into(),
            amount: value.amount.as_i64(),
        }
    }
}

/// 損益計算書のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProfitAndLossDto {
    /// 収益科目。
    pub revenues: Vec<AccountBalanceDto>,
    /// 費用科目。
    pub expenses: Vec<AccountBalanceDto>,
    /// 収益合計。
    pub total_revenue: i64,
    /// 費用合計。
    pub total_expense: i64,
    /// 当期純利益（負なら純損失）。
    pub net_income: i64,
}

impl From<ProfitAndLoss> for ProfitAndLossDto {
    fn from(value: ProfitAndLoss) -> Self {
        Self {
            revenues: value.revenues.into_iter().map(Into::into).collect(),
            expenses: value.expenses.into_iter().map(Into::into).collect(),
            total_revenue: value.total_revenue.as_i64(),
            total_expense: value.total_expense.as_i64(),
            net_income: value.net_income.as_i64(),
        }
    }
}

/// 貸借対照表のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BalanceSheetDto {
    /// 資産科目。
    pub assets: Vec<AccountBalanceDto>,
    /// 負債科目。
    pub liabilities: Vec<AccountBalanceDto>,
    /// 純資産科目。
    pub equity: Vec<AccountBalanceDto>,
    /// 資産合計。
    pub total_assets: i64,
    /// 負債合計。
    pub total_liabilities: i64,
    /// 純資産合計（当期純利益を除く）。
    pub total_equity: i64,
    /// 当期純利益。
    pub net_income: i64,
    /// 負債 + 純資産 + 当期純利益。
    pub total_liabilities_and_equity: i64,
}

impl From<BalanceSheet> for BalanceSheetDto {
    fn from(value: BalanceSheet) -> Self {
        Self {
            assets: value.assets.into_iter().map(Into::into).collect(),
            liabilities: value.liabilities.into_iter().map(Into::into).collect(),
            equity: value.equity.into_iter().map(Into::into).collect(),
            total_assets: value.total_assets.as_i64(),
            total_liabilities: value.total_liabilities.as_i64(),
            total_equity: value.total_equity.as_i64(),
            net_income: value.net_income.as_i64(),
            total_liabilities_and_equity: value.total_liabilities_and_equity.as_i64(),
        }
    }
}

/// 総勘定元帳の 1 行。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeneralLedgerEntryDto {
    /// 仕訳 ID。
    pub journal_id: i64,
    /// 取引日。
    pub date: String,
    /// 摘要。
    pub description: String,
    /// 取引先。
    pub counterparty: Option<String>,
    /// 借方か貸方か。
    pub side: SideDto,
    /// 金額（円）。
    pub amount: i64,
    /// 消費税区分。
    pub tax_category: TaxCategoryDto,
    /// この行までの符号付き残高（借方正）。
    pub running_balance: i64,
}

impl From<GeneralLedgerEntry> for GeneralLedgerEntryDto {
    fn from(value: GeneralLedgerEntry) -> Self {
        Self {
            journal_id: value.journal_id,
            date: value.date.as_str().to_owned(),
            description: value.description,
            counterparty: value.counterparty,
            side: value.side.into(),
            amount: value.amount.as_i64(),
            tax_category: value.tax_category.into(),
            running_balance: value.running_balance.as_i64(),
        }
    }
}

/// 総勘定元帳のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GeneralLedgerDto {
    /// 勘定科目。
    pub account: AccountDto,
    /// 期首残高。
    pub opening: Option<OpeningBalanceDto>,
    /// 明細。
    pub entries: Vec<GeneralLedgerEntryDto>,
    /// 期末残高（借方正）。
    pub closing_balance: i64,
}

impl From<GeneralLedger> for GeneralLedgerDto {
    fn from(value: GeneralLedger) -> Self {
        Self {
            account: value.account.into(),
            opening: value.opening.map(Into::into),
            entries: value.entries.into_iter().map(Into::into).collect(),
            closing_balance: value.closing_balance.as_i64(),
        }
    }
}

/// 仕訳帳のレスポンス。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JournalBookDto {
    /// 仕訳（日付昇順・ID 昇順）。
    pub journals: Vec<JournalDto>,
    /// 借方合計。
    pub total_debit: i64,
    /// 貸方合計。
    pub total_credit: i64,
}

impl From<JournalBook> for JournalBookDto {
    fn from(value: JournalBook) -> Self {
        Self {
            journals: value.journals.into_iter().map(Into::into).collect(),
            total_debit: value.total_debit.as_i64(),
            total_credit: value.total_credit.as_i64(),
        }
    }
}

/// 生存確認のレスポンス。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HealthDto {
    /// `"ok"`。
    pub status: &'static str,
}

/// エラー封筒の本体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorBody {
    /// 機械可読コード。
    pub code: &'static str,
    /// 人間向けメッセージ。
    pub message: String,
    /// 詳細（任意）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Value>,
}

/// エラー封筒。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorEnvelope {
    /// エラー本体。
    pub error: ErrorBody,
}

/// 仕訳リクエストの共通部分を `NewJournal` に変換する。
///
/// # Errors
///
/// 日付が `YYYY-MM-DD` として不正なとき（[`ApiError::BadRequest`]）。
pub(crate) fn to_new_journal(
    date: &str,
    description: String,
    counterparty: Option<String>,
    source: String,
    lines: Vec<JournalLineInput>,
) -> Result<NewJournal, crate::error::ApiError> {
    let date = choai_core::IsoDate::new(date)
        .map_err(|err| crate::error::ApiError::BadRequest(format!("date が不正です: {err}")))?;
    let lines = lines
        .into_iter()
        .map(|line| JournalLine {
            side: line.side.into(),
            account_code: line.account_code,
            amount: Yen::new(line.amount),
            tax_category: line.tax_category.into(),
        })
        .collect();
    Ok(NewJournal {
        date,
        description,
        counterparty,
        source,
        lines,
    })
}

/// `TaxYear` を作る（範囲外は 400）。
///
/// # Errors
///
/// `year` が 1〜9999 の範囲外のとき。
pub(crate) fn parse_year(year: i32) -> Result<TaxYear, crate::error::ApiError> {
    TaxYear::new(year)
        .map_err(|err| crate::error::ApiError::BadRequest(format!("year が不正です: {err}")))
}
