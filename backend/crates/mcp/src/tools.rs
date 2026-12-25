//! MCP ツールの実装（`core` / `store` の既存関数を呼ぶだけ）。

use choai_core::ledger::assets::FixedAsset;
use choai_core::ledger::validate_journal;
use choai_core::securities::{
    CarryoverLoss, ListedSecuritiesTaxInput, RsuVest, SecuritiesAccount, SecuritiesIncome,
    SecuritiesInstrument, SecuritiesTransaction, calculate_listed_securities_tax,
};
use choai_core::tax::{
    ForeignTaxCarryover, calculate_foreign_tax_credit, calculate_income_tax,
    calculate_income_tax_with_securities,
};
use choai_core::{FxRate, IsoDate, Journal, NewJournal, RateKind, RateRequest, SourceRef};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{tool, tool_router};
use serde::Serialize;
use serde_json::json;

use crate::ChoaiServer;
use crate::dto::{
    AddJournalArgs, DepreciationScheduleArgs, FiscalYearArgs, ForeignTaxCreditArgs,
    GeneralLedgerArgs, GetImportSourceArgs, IncomeTaxArgs, LookupFxRateArgs, PreviewJournalArgs,
    SearchJournalsArgs, SecuritiesTaxArgs,
};
use crate::envelope::ToolEnvelope;
use crate::error::{ToolResult, domain_error, failure, store_error};

fn read_ok<T: Serialize>(data: &T, fiscal_year: Option<i32>) -> ToolResult {
    let envelope = ToolEnvelope::read(data, fiscal_year)
        .map_err(|err| failure("serialization_error", err.to_string()))?;
    let value = serde_json::to_value(&envelope)
        .map_err(|err| failure("serialization_error", err.to_string()))?;
    Ok(CallToolResult::structured(value))
}

fn calc_ok<T: Serialize>(
    result: &T,
    assumptions: Vec<String>,
    sources: Vec<SourceRef>,
    disclaimer: &str,
    fiscal_year: Option<i32>,
) -> ToolResult {
    let envelope = ToolEnvelope::calculated(result, assumptions, sources, disclaimer, fiscal_year)
        .map_err(|err| failure("serialization_error", err.to_string()))?;
    let value = serde_json::to_value(&envelope)
        .map_err(|err| failure("serialization_error", err.to_string()))?;
    Ok(CallToolResult::structured(value))
}

#[derive(Debug, Serialize)]
struct ImportSourceView<'a> {
    id: i64,
    source: &'a str,
    kind: &'static str,
    file_name: Option<&'a str>,
    file_sha256: &'a str,
    imported_at: &'a str,
    rows_total: i64,
    rows_imported: i64,
    rows_duplicate: i64,
}

fn import_source_view(record: &choai_store::ImportSourceRecord) -> ImportSourceView<'_> {
    ImportSourceView {
        id: record.id,
        source: &record.source,
        kind: record.kind.as_str(),
        file_name: record.file_name.as_deref(),
        file_sha256: &record.file_sha256,
        imported_at: &record.imported_at,
        rows_total: record.rows_total,
        rows_imported: record.rows_imported,
        rows_duplicate: record.rows_duplicate,
    }
}

#[derive(Debug, Serialize)]
struct SecuritiesLedger {
    accounts: Vec<SecuritiesAccount>,
    instruments: Vec<SecuritiesInstrument>,
    transactions: Vec<SecuritiesTransaction>,
    income: Vec<SecuritiesIncome>,
    rsu_vests: Vec<RsuVest>,
    loss_carryovers: Vec<CarryoverLoss>,
    foreign_tax_carryovers: Vec<ForeignTaxCarryover>,
}

#[tool_router(router = tool_router, vis = "pub(crate)")]
impl ChoaiServer {
    /// 会計年度の一覧を返す。
    #[tool]
    pub async fn get_fiscal_years(&self) -> ToolResult {
        let years = self
            .db
            .list_fiscal_years()
            .map_err(|err| store_error(&err))?;
        read_ok(&years, None)
    }

    /// 勘定科目の一覧を返す。
    #[tool]
    pub async fn list_accounts(&self) -> ToolResult {
        let accounts = self.db.list_accounts().map_err(|err| store_error(&err))?;
        read_ok(&accounts, None)
    }

    /// 年分の仕訳を検索する（摘要・取引先・出所・明細科目コードの部分一致）。
    #[tool]
    pub async fn search_journals(
        &self,
        Parameters(args): Parameters<SearchJournalsArgs>,
    ) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let limit = args
            .limit_count()
            .map_err(|err| failure("validation_error", err))?;
        let journals = self
            .db
            .list_journals(year)
            .map_err(|err| store_error(&err))?;
        let matched: Vec<Journal> = match args.query.as_deref() {
            Some(query) if !query.is_empty() => journals
                .into_iter()
                .filter(|journal| journal_matches(journal, query))
                .collect(),
            _ => journals,
        };
        let total = matched.len();
        let journals: Vec<Journal> = matched.into_iter().take(limit).collect();
        read_ok(
            &json!({"journals": journals, "total": total}),
            Some(year.year()),
        )
    }

    /// 残高試算表を返す。
    #[tool]
    pub async fn trial_balance(&self, Parameters(args): Parameters<FiscalYearArgs>) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let report = self
            .db
            .trial_balance(year)
            .map_err(|err| store_error(&err))?;
        read_ok(&report, Some(year.year()))
    }

    /// 損益計算書を返す。
    #[tool]
    pub async fn profit_and_loss(
        &self,
        Parameters(args): Parameters<FiscalYearArgs>,
    ) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let report = self
            .db
            .profit_and_loss(year)
            .map_err(|err| store_error(&err))?;
        read_ok(&report, Some(year.year()))
    }

    /// 貸借対照表を返す。
    #[tool]
    pub async fn balance_sheet(&self, Parameters(args): Parameters<FiscalYearArgs>) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let report = self
            .db
            .balance_sheet(year)
            .map_err(|err| store_error(&err))?;
        read_ok(&report, Some(year.year()))
    }

    /// 総勘定元帳（1 科目）を返す。
    #[tool]
    pub async fn general_ledger(
        &self,
        Parameters(args): Parameters<GeneralLedgerArgs>,
    ) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let ledger = self
            .db
            .general_ledger(year, &args.account_code)
            .map_err(|err| store_error(&err))?;
        read_ok(&ledger, Some(year.year()))
    }

    /// 仕訳帳を返す。
    #[tool]
    pub async fn journal_book(&self, Parameters(args): Parameters<FiscalYearArgs>) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let book = self
            .db
            .journal_book(year)
            .map_err(|err| store_error(&err))?;
        read_ok(&book, Some(year.year()))
    }

    /// 固定資産の一覧を返す。
    #[tool]
    pub async fn list_fixed_assets(&self) -> ToolResult {
        let assets: Vec<FixedAsset> = self
            .db
            .list_fixed_assets()
            .map_err(|err| store_error(&err))?;
        read_ok(&assets, None)
    }

    /// 固定資産の償却スケジュールを返す。
    #[tool]
    pub async fn depreciation_schedule(
        &self,
        Parameters(args): Parameters<DepreciationScheduleArgs>,
    ) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let schedule = self
            .db
            .depreciation_schedule(args.asset_id, year)
            .map_err(|err| store_error(&err))?;
        read_ok(&schedule, Some(year.year()))
    }

    /// 帳簿・証券台帳・監査ログの整合を検査する。
    #[tool]
    pub async fn verify_ledger(&self) -> ToolResult {
        let report = self.db.verify_ledger().map_err(|err| store_error(&err))?;
        read_ok(&report, None)
    }

    /// 為替レートを要求日にさかのぼって参照する。
    #[tool]
    pub async fn lookup_fx_rate(
        &self,
        Parameters(args): Parameters<LookupFxRateArgs>,
    ) -> ToolResult {
        let date = IsoDate::new(&args.date)
            .map_err(|err| failure("validation_error", format!("date が不正です: {err}")))?;
        let Some(kind) = RateKind::parse(&args.kind) else {
            return Err(failure(
                "validation_error",
                format!("未知のレート種別です: {}", args.kind),
            ));
        };
        let request = RateRequest {
            date,
            kind,
            source: args.source,
        };
        let selection = self
            .db
            .with_conn(|conn| choai_store::fx::lookup_rate(conn, &request))
            .map_err(|err| store_error(&err))?;
        let rate: FxRate = selection.rate;
        let result = json!({
            "rate": rate,
            "requested_date": selection.requested_date.as_str(),
            "used_date": selection.used_date.as_str(),
            "shifted": selection.shifted,
        });
        read_ok(&result, Some(selection.requested_date.year()))
    }

    /// 取込履歴の一覧を返す。
    #[tool]
    pub async fn list_import_sources(&self) -> ToolResult {
        let records = self
            .db
            .list_import_sources()
            .map_err(|err| store_error(&err))?;
        let views: Vec<ImportSourceView<'_>> = records.iter().map(import_source_view).collect();
        read_ok(&views, None)
    }

    /// 取込履歴を 1 件返す。
    #[tool]
    pub async fn get_import_source(
        &self,
        Parameters(args): Parameters<GetImportSourceArgs>,
    ) -> ToolResult {
        let record = self
            .db
            .get_import_source(args.id)
            .map_err(|err| store_error(&err))?
            .ok_or_else(|| {
                failure(
                    "not_found",
                    format!("取込履歴が見つかりません: {}", args.id),
                )
            })?;
        read_ok(&import_source_view(&record), None)
    }

    /// 証券台帳（口座・銘柄・取引・収益・RSU・繰越）の全一覧を返す。
    #[tool]
    pub async fn securities_ledger(&self) -> ToolResult {
        let ledger = SecuritiesLedger {
            accounts: self
                .db
                .list_securities_accounts()
                .map_err(|err| store_error(&err))?,
            instruments: self
                .db
                .list_securities_instruments()
                .map_err(|err| store_error(&err))?,
            transactions: self
                .db
                .list_securities_transactions()
                .map_err(|err| store_error(&err))?,
            income: self
                .db
                .list_securities_income()
                .map_err(|err| store_error(&err))?,
            rsu_vests: self.db.list_rsu_vests().map_err(|err| store_error(&err))?,
            loss_carryovers: self
                .db
                .list_securities_carryovers()
                .map_err(|err| store_error(&err))?,
            foreign_tax_carryovers: self
                .db
                .list_foreign_tax_carryovers()
                .map_err(|err| store_error(&err))?,
        };
        read_ok(&ledger, None)
    }

    /// 所得税・復興特別所得税・申告納税額を計算する。
    #[tool]
    pub async fn calc_income_tax(&self, Parameters(args): Parameters<IncomeTaxArgs>) -> ToolResult {
        let core = args
            .into_core()
            .map_err(|err| failure("validation_error", err))?;
        let result = match core.securities {
            Some(securities) => calculate_income_tax_with_securities(
                &core.input,
                &securities,
                &core.foreign_tax_credit,
                &core.carryovers,
            ),
            None => calculate_income_tax(&core.input),
        }
        .map_err(|err| domain_error(&err))?;
        calc_ok(
            &result,
            result.assumptions.clone(),
            result.sources.clone(),
            result.disclaimer,
            Some(result.tax_year.year()),
        )
    }

    /// 外国税額控除を計算する。
    #[tool]
    pub async fn calc_foreign_tax_credit(
        &self,
        Parameters(args): Parameters<ForeignTaxCreditArgs>,
    ) -> ToolResult {
        let core = args
            .into_core()
            .map_err(|err| failure("validation_error", err))?;
        let input = core.input();
        let result = calculate_foreign_tax_credit(&input).map_err(|err| domain_error(&err))?;
        calc_ok(
            &result,
            result.assumptions.clone(),
            result.sources.clone(),
            result.disclaimer,
            Some(core.tax_year.year()),
        )
    }

    /// 保存済みの証券レコードから年分の証券税額を計算する。
    #[tool]
    pub async fn calc_securities_tax(
        &self,
        Parameters(args): Parameters<SecuritiesTaxArgs>,
    ) -> ToolResult {
        let year = args
            .tax_year()
            .map_err(|err| failure("validation_error", err))?;
        let reporting = args
            .reporting_tuples()
            .map_err(|err| failure("validation_error", err))?;
        let dividend_taxation = args
            .dividend_taxation_entries()
            .map_err(|err| failure("validation_error", err))?;
        let dividend_method = args
            .dividend_method()
            .map_err(|err| failure("validation_error", err))?;
        let accounts = self
            .db
            .list_securities_accounts()
            .map_err(|err| store_error(&err))?;
        let instruments = self
            .db
            .list_securities_instruments()
            .map_err(|err| store_error(&err))?;
        let transactions = self
            .db
            .list_securities_transactions()
            .map_err(|err| store_error(&err))?;
        let rsu_vests = self.db.list_rsu_vests().map_err(|err| store_error(&err))?;
        let income = self
            .db
            .list_securities_income()
            .map_err(|err| store_error(&err))?;
        let carryover_losses = self
            .db
            .list_securities_carryovers()
            .map_err(|err| store_error(&err))?;
        let result = calculate_listed_securities_tax(&ListedSecuritiesTaxInput {
            tax_year: year,
            accounts: &accounts,
            instruments: &instruments,
            transactions: &transactions,
            rsu_vests: &rsu_vests,
            income: &income,
            reporting: &reporting,
            dividend_taxation: &dividend_taxation,
            dividend_method,
            carryover_losses: &carryover_losses,
        })
        .map_err(|err| domain_error(&err))?;
        calc_ok(
            &result,
            result.assumptions.clone(),
            result.sources.clone(),
            result.disclaimer,
            Some(year.year()),
        )
    }

    /// 仕訳下書きを検証する（書き込みはしない）。
    #[tool]
    pub async fn preview_journal(
        &self,
        Parameters(args): Parameters<PreviewJournalArgs>,
    ) -> ToolResult {
        let new_journal = match args.into_core() {
            Ok(journal) => journal,
            Err(message) => {
                return read_ok(&json!({"valid": false, "error": message}), None);
            }
        };
        let accounts = self.db.list_accounts().map_err(|err| store_error(&err))?;
        match validate_journal(&new_journal, &accounts) {
            Ok(validated) => {
                let lines = serde_json::to_value(&new_journal.lines)
                    .map_err(|err| failure("serialization_error", err.to_string()))?;
                let journal = json!({
                    "date": new_journal.date.as_str(),
                    "description": new_journal.description,
                    "counterparty": new_journal.counterparty,
                    "source": new_journal.source,
                    "lines": lines,
                });
                read_ok(
                    &json!({
                        "valid": true,
                        "fiscal_year": validated.fiscal_year.year(),
                        "content_hash": validated.content_hash,
                        "journal": journal,
                    }),
                    Some(validated.fiscal_year.year()),
                )
            }
            Err(err) => read_ok(&json!({"valid": false, "error": err.to_string()}), None),
        }
    }

    /// 仕訳を下書き登録する（`source` は `"mcp"` 固定。更新・削除・締めは不可）。
    #[tool]
    pub async fn add_journal(&self, Parameters(args): Parameters<AddJournalArgs>) -> ToolResult {
        let input: NewJournal = args
            .into_core()
            .map_err(|err| failure("validation_error", err))?;
        let created = self
            .db
            .create_journal(&input)
            .map_err(|err| domain_error(&err))?;
        let envelope = ToolEnvelope::write(&created, Some(created.fiscal_year.year()))
            .map_err(|err| failure("serialization_error", err.to_string()))?;
        let value = serde_json::to_value(&envelope)
            .map_err(|err| failure("serialization_error", err.to_string()))?;
        Ok(CallToolResult::structured(value))
    }
}

fn journal_matches(journal: &Journal, query: &str) -> bool {
    journal.description.contains(query)
        || journal
            .counterparty
            .as_deref()
            .is_some_and(|value| value.contains(query))
        || journal.source.contains(query)
        || journal
            .lines
            .iter()
            .any(|line| line.account_code.contains(query))
}
