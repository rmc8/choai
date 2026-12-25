//! ツール入力 DTO（JSON Schema 付き）とドメイン型への変換。
//!
//! API の DTO とは独立に定義する（`mcp` は `api` に依存しない）。
//! 税計算の入力は `/v1/tax/income`・`/v1/tax/foreign-credit` と同形。

use choai_core::ledger::JournalLine;
use choai_core::securities::{
    AccountReporting, DividendTaxation, DividendTaxationEntry, DividendTaxationMethod,
};
use choai_core::tax::{
    BlueDeduction, ForeignTaxCarryover, ForeignTaxCreditExtra, ForeignTaxCreditInput,
    GeneralDividendIncome, IncomeTaxInput, LifeInsurancePaid, LocalTaxResidence,
    MedicalExpenseInput, MedicalMethod, SecuritiesTaxSummary,
};
use choai_core::{IsoDate, NewJournal, Side, TaxCategory, TaxYear, Yen};
use schemars::JsonSchema;
use serde::Deserialize;

fn parse_tax_year(year: i32, field: &str) -> Result<TaxYear, String> {
    TaxYear::new(year).map_err(|err| format!("{field} が不正です: {err}"))
}

fn parse_date(value: &str, field: &str) -> Result<IsoDate, String> {
    IsoDate::new(value).map_err(|err| format!("{field} が不正です: {err}"))
}

/// 対象年分の指定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FiscalYearArgs {
    /// 対象年分（西暦。1〜9999）。
    pub fiscal_year: i32,
}

impl FiscalYearArgs {
    /// 年分を検証する。
    ///
    /// # Errors
    ///
    /// 1〜9999 の範囲外のとき。
    pub fn tax_year(&self) -> Result<TaxYear, String> {
        parse_tax_year(self.fiscal_year, "fiscal_year")
    }
}

/// 仕訳検索の入力。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SearchJournalsArgs {
    /// 対象年分（西暦。1〜9999）。
    pub fiscal_year: i32,
    /// 摘要・取引先・出所・明細科目コードへの部分一致（任意）。
    #[serde(default)]
    pub query: Option<String>,
    /// 返す最大件数（既定 50、1〜200）。
    #[serde(default)]
    pub limit: Option<u16>,
}

impl SearchJournalsArgs {
    /// 年分を検証する。
    ///
    /// # Errors
    ///
    /// 1〜9999 の範囲外のとき。
    pub fn tax_year(&self) -> Result<TaxYear, String> {
        parse_tax_year(self.fiscal_year, "fiscal_year")
    }

    /// 上限件数を検証する（既定 50、1〜200）。
    ///
    /// # Errors
    ///
    /// 1〜200 の範囲外のとき。
    pub fn limit_count(&self) -> Result<usize, String> {
        match self.limit {
            None => Ok(50),
            Some(0 | 201..) => Err(format!("limit は 1〜200 にしてください: {:?}", self.limit)),
            Some(value) => Ok(usize::from(value)),
        }
    }
}

/// 総勘定元帳の入力。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GeneralLedgerArgs {
    /// 対象年分（西暦。1〜9999）。
    pub fiscal_year: i32,
    /// 勘定科目コード。
    pub account_code: String,
}

impl GeneralLedgerArgs {
    /// 年分を検証する。
    ///
    /// # Errors
    ///
    /// 1〜9999 の範囲外のとき。
    pub fn tax_year(&self) -> Result<TaxYear, String> {
        parse_tax_year(self.fiscal_year, "fiscal_year")
    }
}

/// 償却スケジュールの入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DepreciationScheduleArgs {
    /// 固定資産 ID。
    pub asset_id: i64,
    /// この年分までのスケジュールを返す（1〜9999）。
    pub through_year: i32,
}

impl DepreciationScheduleArgs {
    /// 年分を検証する。
    ///
    /// # Errors
    ///
    /// 1〜9999 の範囲外のとき。
    pub fn tax_year(&self) -> Result<TaxYear, String> {
        parse_tax_year(self.through_year, "through_year")
    }
}

/// 為替レート参照の入力。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LookupFxRateArgs {
    /// 要求日（`YYYY-MM-DD`）。
    pub date: String,
    /// レート種別（`"ttm"` / `"tts"` / `"ttb"`）。
    pub kind: String,
    /// 出所の識別子。
    pub source: String,
}

/// 取込履歴の取得入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetImportSourceArgs {
    /// 履歴 ID。
    pub id: i64,
}

/// 仕訳明細の貸借。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum JournalSideArg {
    /// 借方。
    Debit,
    /// 貸方。
    Credit,
}

impl From<JournalSideArg> for Side {
    fn from(value: JournalSideArg) -> Self {
        match value {
            JournalSideArg::Debit => Self::Debit,
            JournalSideArg::Credit => Self::Credit,
        }
    }
}

/// 仕訳明細の消費税区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum JournalTaxCategoryArg {
    /// 不課税・対象外。
    #[default]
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

impl From<JournalTaxCategoryArg> for TaxCategory {
    fn from(value: JournalTaxCategoryArg) -> Self {
        match value {
            JournalTaxCategoryArg::OutOfScope => Self::OutOfScope,
            JournalTaxCategoryArg::Exempt => Self::Exempt,
            JournalTaxCategoryArg::TaxableSale10 => Self::TaxableSale10,
            JournalTaxCategoryArg::TaxableSale8 => Self::TaxableSale8,
            JournalTaxCategoryArg::TaxablePurchase10 => Self::TaxablePurchase10,
            JournalTaxCategoryArg::TaxablePurchase8 => Self::TaxablePurchase8,
        }
    }
}

/// 仕訳明細の入力。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct JournalLineArgs {
    /// 借方か貸方か（`"debit"` / `"credit"`）。
    pub side: JournalSideArg,
    /// 勘定科目コード。
    pub account_code: String,
    /// 金額（円。正の整数）。
    pub amount: i64,
    /// 消費税区分（既定 `out_of_scope`）。
    #[serde(default)]
    pub tax_category: JournalTaxCategoryArg,
}

impl JournalLineArgs {
    fn into_core(self) -> JournalLine {
        JournalLine {
            side: self.side.into(),
            account_code: self.account_code,
            amount: Yen::new(self.amount),
            tax_category: self.tax_category.into(),
        }
    }
}

/// 仕訳下書きの検証入力（`preview_journal`）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PreviewJournalArgs {
    /// 取引日（`YYYY-MM-DD`）。
    pub date: String,
    /// 摘要（1〜256 文字）。
    pub description: String,
    /// 取引先（任意。1〜128 文字）。
    #[serde(default)]
    pub counterparty: Option<String>,
    /// 出所・由来（1〜64 文字）。
    pub source: String,
    /// 明細（2 行以上、貸借一致）。
    pub lines: Vec<JournalLineArgs>,
}

impl PreviewJournalArgs {
    /// ドメインの仕訳入力に変換する。
    ///
    /// # Errors
    ///
    /// 日付が `YYYY-MM-DD` でないとき。
    pub fn into_core(self) -> Result<NewJournal, String> {
        Ok(NewJournal {
            date: parse_date(&self.date, "date")?,
            description: self.description,
            counterparty: self.counterparty,
            source: self.source,
            lines: self
                .lines
                .into_iter()
                .map(JournalLineArgs::into_core)
                .collect(),
        })
    }
}

/// 仕訳下書きの登録入力（`add_journal`。`source` は `"mcp"` 固定）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AddJournalArgs {
    /// 取引日（`YYYY-MM-DD`）。
    pub date: String,
    /// 摘要（1〜256 文字）。
    pub description: String,
    /// 取引先（任意。1〜128 文字）。
    #[serde(default)]
    pub counterparty: Option<String>,
    /// 明細（2 行以上、貸借一致）。
    pub lines: Vec<JournalLineArgs>,
}

impl AddJournalArgs {
    /// `source = "mcp"` でドメインの仕訳入力に変換する。
    ///
    /// # Errors
    ///
    /// 日付が `YYYY-MM-DD` でないとき。
    pub fn into_core(self) -> Result<NewJournal, String> {
        Ok(NewJournal {
            date: parse_date(&self.date, "date")?,
            description: self.description,
            counterparty: self.counterparty,
            source: "mcp".to_owned(),
            lines: self
                .lines
                .into_iter()
                .map(JournalLineArgs::into_core)
                .collect(),
        })
    }
}

/// 申告区分の指定。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountReportingEntryArgs {
    /// 口座 ID。
    pub account_id: i64,
    /// 申告区分（`"report"` / `"omit"`）。
    pub reporting: String,
}

/// 配当・利子の課税方法の指定。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DividendTaxationEntryArgs {
    /// 口座 ID。
    pub account_id: i64,
    /// 課税方法（`"separate"` / `"omit"`）。
    pub taxation: String,
}

/// 証券税計算の入力（`calc_securities_tax`）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SecuritiesTaxArgs {
    /// 対象年分（西暦。1〜9999）。
    pub tax_year: i32,
    /// 口座ごとの申告区分（未指定は `report`）。
    #[serde(default)]
    pub reporting: Vec<AccountReportingEntryArgs>,
    /// 口座ごとの配当・利子の課税方法（未指定は `separate`）。
    #[serde(default)]
    pub dividend_taxation: Vec<DividendTaxationEntryArgs>,
    /// 申告する配当等の課税方法（`"separate"` 既定 / `"general"`）。
    #[serde(default)]
    pub dividend_method: Option<String>,
}

impl SecuritiesTaxArgs {
    /// 年分を検証する。
    ///
    /// # Errors
    ///
    /// 1〜9999 の範囲外のとき。
    pub fn tax_year(&self) -> Result<TaxYear, String> {
        parse_tax_year(self.tax_year, "tax_year")
    }

    /// 申告区分をドメインのタプル列に変換する。
    ///
    /// # Errors
    ///
    /// 未知の申告区分のとき。
    pub fn reporting_tuples(&self) -> Result<Vec<(i64, AccountReporting)>, String> {
        self.reporting
            .iter()
            .map(|entry| match entry.reporting.as_str() {
                "report" => Ok((entry.account_id, AccountReporting::Report)),
                "omit" => Ok((entry.account_id, AccountReporting::Omit)),
                other => Err(format!("未知の申告区分です: {other}")),
            })
            .collect()
    }

    /// 配当・利子の課税方法をドメイン型に変換する。
    ///
    /// # Errors
    ///
    /// 未知の課税方法のとき。
    pub fn dividend_taxation_entries(&self) -> Result<Vec<DividendTaxationEntry>, String> {
        self.dividend_taxation
            .iter()
            .map(|entry| match entry.taxation.as_str() {
                "separate" => Ok(DividendTaxationEntry {
                    account_id: entry.account_id,
                    taxation: DividendTaxation::Separate,
                }),
                "omit" => Ok(DividendTaxationEntry {
                    account_id: entry.account_id,
                    taxation: DividendTaxation::Omit,
                }),
                other => Err(format!("未知の課税方法です: {other}")),
            })
            .collect()
    }

    /// 申告する配当等の課税方法を変換する。
    ///
    /// # Errors
    ///
    /// 未知の課税方法のとき。
    pub fn dividend_method(&self) -> Result<DividendTaxationMethod, String> {
        match self.dividend_method.as_deref() {
            None | Some("separate") => Ok(DividendTaxationMethod::Separate),
            Some("general") => Ok(DividendTaxationMethod::General),
            Some(other) => Err(format!("未知の配当の課税方法です: {other}")),
        }
    }
}

/// 青色申告特別控除の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum BlueDeductionArg {
    /// 白色申告（控除なし）。
    #[default]
    None,
    /// 10 万円。
    TenMan,
    /// 55 万円。
    FiftyFiveMan,
    /// 65 万円。
    SixtyFiveMan,
}

impl From<BlueDeductionArg> for BlueDeduction {
    fn from(value: BlueDeductionArg) -> Self {
        match value {
            BlueDeductionArg::None => Self::None,
            BlueDeductionArg::TenMan => Self::TenMan,
            BlueDeductionArg::FiftyFiveMan => Self::FiftyFiveMan,
            BlueDeductionArg::SixtyFiveMan => Self::SixtyFiveMan,
        }
    }
}

/// 医療費控除の計算方法。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum MedicalMethodArg {
    /// 通常の医療費控除とセルフメディケーション税制の大きい方。
    #[default]
    Auto,
    /// 通常の医療費控除。
    Normal,
    /// セルフメディケーション税制。
    SelfMedication,
}

impl From<MedicalMethodArg> for MedicalMethod {
    fn from(value: MedicalMethodArg) -> Self {
        match value {
            MedicalMethodArg::Auto => Self::Auto,
            MedicalMethodArg::Normal => Self::Normal,
            MedicalMethodArg::SelfMedication => Self::SelfMedication,
        }
    }
}

/// 住民税の区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum LocalTaxResidenceArg {
    /// 指定都市以外の区域内に住所。
    #[default]
    NonDesignatedCity,
    /// 指定都市の区域内に住所。
    DesignatedCity,
    /// 申告年分の翌年 1 月 1 日に国内に住所がない。
    OverseasOnNextJanuaryFirst,
}

impl From<LocalTaxResidenceArg> for LocalTaxResidence {
    fn from(value: LocalTaxResidenceArg) -> Self {
        match value {
            LocalTaxResidenceArg::NonDesignatedCity => Self::NonDesignatedCity,
            LocalTaxResidenceArg::DesignatedCity => Self::DesignatedCity,
            LocalTaxResidenceArg::OverseasOnNextJanuaryFirst => Self::OverseasOnNextJanuaryFirst,
        }
    }
}

/// 生命保険料の年間支払額。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct LifeInsurancePaidArgs {
    /// 新契約の一般生命保険料。
    #[serde(default)]
    pub general_new: i64,
    /// 旧契約の一般生命保険料。
    #[serde(default)]
    pub general_old: i64,
    /// 介護医療保険料（新契約）。
    #[serde(default)]
    pub medical_care: i64,
    /// 個人年金保険料（新契約）。
    #[serde(default)]
    pub pension_new: i64,
    /// 個人年金保険料（旧契約）。
    #[serde(default)]
    pub pension_old: i64,
}

impl From<LifeInsurancePaidArgs> for LifeInsurancePaid {
    fn from(value: LifeInsurancePaidArgs) -> Self {
        Self {
            general_new: Yen::new(value.general_new),
            general_old: Yen::new(value.general_old),
            medical_care: Yen::new(value.medical_care),
            pension_new: Yen::new(value.pension_new),
            pension_old: Yen::new(value.pension_old),
        }
    }
}

/// 医療費控除の入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct MedicalExpenseArgs {
    /// 支払った医療費。
    #[serde(default)]
    pub expenses: i64,
    /// 保険金・高額療養費等で補てんされる金額。
    #[serde(default)]
    pub reimbursed: i64,
    /// セルフメディケーション対象の購入費。
    #[serde(default)]
    pub self_medication_expenses: i64,
    /// 健康診断・予防接種等の一定の取組をしているか。
    #[serde(default)]
    pub self_medication_eligible: bool,
    /// 計算方法。
    #[serde(default)]
    pub method: MedicalMethodArg,
}

impl From<MedicalExpenseArgs> for MedicalExpenseInput {
    fn from(value: MedicalExpenseArgs) -> Self {
        Self {
            expenses: Yen::new(value.expenses),
            reimbursed: Yen::new(value.reimbursed),
            self_medication_expenses: Yen::new(value.self_medication_expenses),
            self_medication_eligible: value.self_medication_eligible,
            method: value.method.into(),
        }
    }
}

/// 総合課税を選択した配当所得の内訳。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct GeneralDividendArgs {
    /// 国内株式の剰余金配当等。
    #[serde(default)]
    pub domestic_stock: i64,
    /// 証券投資信託の収益の分配。
    #[serde(default)]
    pub fund_distribution: i64,
    /// 外国法人の配当等。
    #[serde(default)]
    pub foreign: i64,
}

impl From<GeneralDividendArgs> for GeneralDividendIncome {
    fn from(value: GeneralDividendArgs) -> Self {
        Self {
            domestic_stock: Yen::new(value.domestic_stock),
            fund_distribution: Yen::new(value.fund_distribution),
            foreign: Yen::new(value.foreign),
        }
    }
}

/// 証券の計算結果から作る所得税への接続サマリー。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SecuritiesTaxSummaryArgs {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// RSU の給与算入額。
    #[serde(default)]
    pub rsu_salary_revenue: i64,
    /// 総合課税の配当所得の内訳。
    #[serde(default)]
    pub general_dividends: GeneralDividendArgs,
    /// 申告分離課税の譲渡所得等（繰越控除前）。
    #[serde(default)]
    pub separate_listed_gain_before: i64,
    /// 申告分離課税の譲渡所得等（繰越控除後）。
    #[serde(default)]
    pub separate_listed_gain_after: i64,
    /// 申告分離課税の配当所得等（繰越控除前）。
    #[serde(default)]
    pub separate_dividend_before: i64,
    /// 申告分離課税の配当所得等（繰越控除後）。
    #[serde(default)]
    pub separate_dividend_after: i64,
    /// 申告分離課税の利子所得等（繰越控除前）。
    #[serde(default)]
    pub separate_interest_before: i64,
    /// 申告分離課税の利子所得等（繰越控除後）。
    #[serde(default)]
    pub separate_interest_after: i64,
    /// 申告対象の源泉徴収税額。
    #[serde(default)]
    pub reported_withholding_tax: i64,
    /// 申告対象の外国源泉税額（円換算）。
    #[serde(default)]
    pub foreign_tax_paid: i64,
    /// 証券記録から算定した国外所得金額。
    #[serde(default)]
    pub foreign_source_income: i64,
}

impl SecuritiesTaxSummaryArgs {
    fn into_core(self) -> Result<SecuritiesTaxSummary, String> {
        Ok(SecuritiesTaxSummary {
            tax_year: parse_tax_year(self.tax_year, "securities.tax_year")?,
            rsu_salary_revenue: Yen::new(self.rsu_salary_revenue),
            general_dividends: self.general_dividends.into(),
            separate_listed_gain_before: Yen::new(self.separate_listed_gain_before),
            separate_listed_gain_after: Yen::new(self.separate_listed_gain_after),
            separate_dividend_before: Yen::new(self.separate_dividend_before),
            separate_dividend_after: Yen::new(self.separate_dividend_after),
            separate_interest_before: Yen::new(self.separate_interest_before),
            separate_interest_after: Yen::new(self.separate_interest_after),
            reported_withholding_tax: Yen::new(self.reported_withholding_tax),
            foreign_tax_paid: Yen::new(self.foreign_tax_paid),
            foreign_source_income: Yen::new(self.foreign_source_income),
        })
    }
}

/// 外国税額控除の追加入力。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCreditExtraArgs {
    /// RSU のうち国外源泉に係る給与所得。
    #[serde(default)]
    pub rsu_foreign_income: i64,
    /// RSU の外国源泉税のうち国外源泉部分。
    #[serde(default)]
    pub rsu_foreign_tax_paid: i64,
    /// 住民税の区分。
    #[serde(default)]
    pub local_tax_residence: LocalTaxResidenceArg,
}

impl From<ForeignTaxCreditExtraArgs> for ForeignTaxCreditExtra {
    fn from(value: ForeignTaxCreditExtraArgs) -> Self {
        Self {
            rsu_foreign_income: Yen::new(value.rsu_foreign_income),
            rsu_foreign_tax_paid: Yen::new(value.rsu_foreign_tax_paid),
            local_tax_residence: value.local_tax_residence.into(),
        }
    }
}

/// 前年以前 3 年内の外国税額控除の繰越残高。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCarryoverArgs {
    /// 残高が生じた年分（1〜9999）。
    pub year: i32,
    /// 控除限度超過額。
    pub excess: i64,
    /// 所得税の控除余裕額。
    pub income_margin: i64,
    /// 道府県民税の控除余裕額。
    pub prefectural_margin: i64,
    /// 市町村民税の控除余裕額。
    pub municipal_margin: i64,
}

impl ForeignTaxCarryoverArgs {
    fn into_core(self) -> Result<ForeignTaxCarryover, String> {
        Ok(ForeignTaxCarryover {
            year: parse_tax_year(self.year, "carryover.year")?,
            excess: Yen::new(self.excess),
            income_margin: Yen::new(self.income_margin),
            prefectural_margin: Yen::new(self.prefectural_margin),
            municipal_margin: Yen::new(self.municipal_margin),
        })
    }
}

/// 所得税計算の入力（`calc_income_tax`。`/v1/tax/income` と同形）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IncomeTaxArgs {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// 給与収入。
    #[serde(default)]
    pub salary_revenue: i64,
    /// 所得金額調整控除の対象か。
    #[serde(default)]
    pub income_adjustment_eligible: bool,
    /// 事業収入。
    #[serde(default)]
    pub business_revenue: i64,
    /// 事業の必要経費。
    #[serde(default)]
    pub business_expenses: i64,
    /// 青色申告特別控除の区分。
    #[serde(default)]
    pub blue_deduction: BlueDeductionArg,
    /// その他の雑所得。
    #[serde(default)]
    pub misc_income: i64,
    /// 社会保険料控除の対象額。
    #[serde(default)]
    pub social_insurance: i64,
    /// 小規模企業共済等掛金控除の対象額。
    #[serde(default)]
    pub small_business_mutual_aid: i64,
    /// 生命保険料の支払額。
    #[serde(default)]
    pub life_insurance: LifeInsurancePaidArgs,
    /// 23 歳未満の扶養親族がいるか。
    #[serde(default)]
    pub dependent_under_23: bool,
    /// 地震保険料の支払額。
    #[serde(default)]
    pub earthquake_insurance: i64,
    /// 旧長期損害保険料の支払額。
    #[serde(default)]
    pub old_long_term_insurance: i64,
    /// 医療費控除の入力。
    #[serde(default)]
    pub medical: MedicalExpenseArgs,
    /// 寄附金控除の対象額。
    #[serde(default)]
    pub donations: i64,
    /// その他の所得控除。
    #[serde(default)]
    pub other_deductions: i64,
    /// 源泉徴収税額。
    #[serde(default)]
    pub withholding_tax: i64,
    /// 証券の計算結果から作る接続サマリー。
    #[serde(default)]
    pub securities: Option<SecuritiesTaxSummaryArgs>,
    /// 外国税額控除の追加入力。`securities` 指定時のみ。
    #[serde(default)]
    pub foreign_tax_credit: Option<ForeignTaxCreditExtraArgs>,
    /// 外国税額控除の繰越。`securities` 指定時のみ。
    #[serde(default)]
    pub foreign_tax_carryovers: Vec<ForeignTaxCarryoverArgs>,
}

/// 所得税計算の内部表現（コア入力と接続部品）。
#[derive(Debug)]
pub struct IncomeTaxCore {
    /// コアの所得税入力。
    pub input: IncomeTaxInput,
    /// 証券接続サマリー。
    pub securities: Option<SecuritiesTaxSummary>,
    /// 外国税額控除の追加入力。
    pub foreign_tax_credit: ForeignTaxCreditExtra,
    /// 外国税額控除の繰越。
    pub carryovers: Vec<ForeignTaxCarryover>,
}

impl IncomeTaxArgs {
    /// コア入力に変換する。
    ///
    /// # Errors
    ///
    /// 年分・証券サマリーの年分・繰越の年分が不正なとき。
    pub fn into_core(self) -> Result<IncomeTaxCore, String> {
        let tax_year = parse_tax_year(self.tax_year, "tax_year")?;
        let securities = self
            .securities
            .map(SecuritiesTaxSummaryArgs::into_core)
            .transpose()?;
        let foreign_tax_credit = self
            .foreign_tax_credit
            .map(ForeignTaxCreditExtra::from)
            .unwrap_or_default();
        let carryovers = self
            .foreign_tax_carryovers
            .into_iter()
            .map(ForeignTaxCarryoverArgs::into_core)
            .collect::<Result<Vec<_>, _>>()?;
        let input = IncomeTaxInput {
            tax_year,
            salary_revenue: Yen::new(self.salary_revenue),
            income_adjustment_eligible: self.income_adjustment_eligible,
            business_revenue: Yen::new(self.business_revenue),
            business_expenses: Yen::new(self.business_expenses),
            blue_deduction: self.blue_deduction.into(),
            misc_income: Yen::new(self.misc_income),
            social_insurance: Yen::new(self.social_insurance),
            small_business_mutual_aid: Yen::new(self.small_business_mutual_aid),
            life_insurance: self.life_insurance.into(),
            dependent_under_23: self.dependent_under_23,
            earthquake_insurance: Yen::new(self.earthquake_insurance),
            old_long_term_insurance: Yen::new(self.old_long_term_insurance),
            medical: self.medical.into(),
            donations: Yen::new(self.donations),
            other_deductions: Yen::new(self.other_deductions),
            withholding_tax: Yen::new(self.withholding_tax),
        };
        Ok(IncomeTaxCore {
            input,
            securities,
            foreign_tax_credit,
            carryovers,
        })
    }
}

/// 外国税額控除の入力（`calc_foreign_tax_credit`。`/v1/tax/foreign-credit` と同形）。
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ForeignTaxCreditArgs {
    /// 対象年分（必須）。
    pub tax_year: i32,
    /// その年分の所得税の額（外国税額控除前）。
    #[serde(default)]
    pub income_tax_before_credit: i64,
    /// その年分の復興特別所得税の額。
    #[serde(default)]
    pub reconstruction_tax_before_credit: i64,
    /// その年分の所得総額。
    #[serde(default)]
    pub total_income_amount: i64,
    /// その年分の国外所得金額。
    #[serde(default)]
    pub foreign_income: i64,
    /// その年分の控除対象外国所得税額。
    #[serde(default)]
    pub foreign_tax_paid: i64,
    /// 住民税の区分。
    #[serde(default)]
    pub local_tax_residence: LocalTaxResidenceArg,
    /// 前年以前 3 年内の繰越残高。
    #[serde(default)]
    pub carryovers: Vec<ForeignTaxCarryoverArgs>,
}

/// 外国税額控除の内部表現（コア入力の所有部品）。
#[derive(Debug)]
pub struct ForeignTaxCreditCore {
    /// 対象年分。
    pub tax_year: TaxYear,
    /// その年分の所得税の額（外国税額控除前）。
    pub income_tax_before_credit: Yen,
    /// その年分の復興特別所得税の額。
    pub reconstruction_tax_before_credit: Yen,
    /// その年分の所得総額。
    pub total_income_amount: Yen,
    /// その年分の国外所得金額。
    pub foreign_income: Yen,
    /// その年分の控除対象外国所得税額。
    pub foreign_tax_paid: Yen,
    /// 住民税の区分。
    pub local_tax_residence: LocalTaxResidence,
    /// 前年以前 3 年内の繰越残高。
    pub carryovers: Vec<ForeignTaxCarryover>,
}

impl ForeignTaxCreditCore {
    /// 借用したコア入力を返す。
    #[must_use]
    pub fn input(&self) -> ForeignTaxCreditInput<'_> {
        ForeignTaxCreditInput {
            tax_year: self.tax_year,
            income_tax_before_credit: self.income_tax_before_credit,
            reconstruction_tax_before_credit: self.reconstruction_tax_before_credit,
            total_income_amount: self.total_income_amount,
            foreign_income: self.foreign_income,
            foreign_tax_paid: self.foreign_tax_paid,
            local_tax_residence: self.local_tax_residence,
            carryovers: &self.carryovers,
        }
    }
}

impl ForeignTaxCreditArgs {
    /// コア入力の部品に変換する。
    ///
    /// # Errors
    ///
    /// 年分・繰越の年分が不正なとき。
    pub fn into_core(self) -> Result<ForeignTaxCreditCore, String> {
        let tax_year = parse_tax_year(self.tax_year, "tax_year")?;
        let carryovers = self
            .carryovers
            .into_iter()
            .map(ForeignTaxCarryoverArgs::into_core)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(ForeignTaxCreditCore {
            tax_year,
            income_tax_before_credit: Yen::new(self.income_tax_before_credit),
            reconstruction_tax_before_credit: Yen::new(self.reconstruction_tax_before_credit),
            total_income_amount: Yen::new(self.total_income_amount),
            foreign_income: Yen::new(self.foreign_income),
            foreign_tax_paid: Yen::new(self.foreign_tax_paid),
            local_tax_residence: self.local_tax_residence.into(),
            carryovers,
        })
    }
}
