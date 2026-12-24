use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use rusqlite::{Connection, Transaction};

use choai_core::ledger::assets::{
    DepreciationEntry, DepreciationPost, DepreciationPostSummary, FixedAsset, NewFixedAsset,
};
use choai_core::securities::{
    NewRsuVest, NewSecuritiesAccount, NewSecuritiesIncome, NewSecuritiesInstrument,
    NewSecuritiesTransaction, RsuVest, SecuritiesAccount, SecuritiesIncome, SecuritiesInstrument,
    SecuritiesTransaction,
};
use choai_core::{
    Account, BalanceSheet, FiscalYear, FiscalYearStatus, GeneralLedger, Journal, JournalBook,
    NewJournal, OpeningBalance, ProfitAndLoss, TaxYear, TrialBalance, VerificationReport,
};

use crate::audit::{self, AuditLogRow, NewAuditEntry};
use crate::backup;
use crate::error::StoreError;
use crate::export;
use crate::fx::{ImportMeta, ImportSummary};
use crate::migrations;

#[derive(Clone, Copy)]
enum Storage {
    File,
    Memory,
}

/// 開いた `SQLite` 接続。1 プロセス 1 接続を `Mutex` で共有する。
///
/// 複数プロセスは `SQLite` のロックと `busy_timeout` で調停する。
#[derive(Debug)]
pub struct Db {
    conn: Mutex<Connection>,
}

impl Db {
    /// ファイル DB を開き、PRAGMA を設定し、マイグレーションを適用する。
    ///
    /// 親ディレクトリは事前に存在していること（作成は runtime の責務）。
    ///
    /// # Errors
    ///
    /// ファイルを開けない、`SQLite` の設定・マイグレーションに失敗した場合。
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let conn = Connection::open(path)?;
        Self::from_connection(conn, Storage::File)
    }

    /// インメモリ DB を開き、PRAGMA とマイグレーションを適用する（テスト用）。
    ///
    /// # Errors
    ///
    /// `SQLite` の設定・マイグレーションに失敗した場合。
    pub fn open_in_memory() -> Result<Self, StoreError> {
        let conn = Connection::open_in_memory()?;
        Self::from_connection(conn, Storage::Memory)
    }

    fn from_connection(mut conn: Connection, storage: Storage) -> Result<Self, StoreError> {
        conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 5000;")?;
        if matches!(storage, Storage::File) {
            conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL;")?;
        }
        migrations::run(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// 現在のスキーマ版（`PRAGMA user_version`）を返す。
    ///
    /// # Errors
    ///
    /// クエリに失敗した、または版が `u32` に収まらない場合。
    pub fn schema_version(&self) -> Result<u32, StoreError> {
        self.with_conn(|conn| {
            let version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
            u32::try_from(version)
                .map_err(|_| StoreError::Migration(format!("invalid schema version: {version}")))
        })
    }

    /// 接続を借用して処理を実行する。
    ///
    /// トランザクション内から `Db` のメソッドを呼ばないこと（`Mutex` の自己デッドロック）。
    ///
    /// # Errors
    ///
    /// `f` が返したエラー、または `SQLite` のエラー。
    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let guard = self.lock();
        f(&guard)
    }

    /// トランザクションを開始し、`Ok` でコミット、`Err` でロールバックする。
    ///
    /// # Errors
    ///
    /// `f` が返したエラー、または `SQLite` のエラー。
    pub fn with_tx<T>(
        &self,
        f: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut guard = self.lock();
        let tx = guard.transaction()?;
        let value = f(&tx)?;
        tx.commit()?;
        Ok(value)
    }

    /// `VACUUM INTO` で一貫したバックアップを作る。`dest` は存在してはならない。
    ///
    /// # Errors
    ///
    /// バックアップ先が既存、パスが扱えない、または `SQLite` のバックアップに失敗した場合。
    pub fn backup_to(&self, dest: &Path) -> Result<(), StoreError> {
        let guard = self.lock();
        backup::backup_to(&guard, dest)
    }

    /// 監査ログを 1 行追記し、挿入した id を返す。
    ///
    /// # Errors
    ///
    /// 保存に失敗した場合（制約違反・DB エラー）。
    pub fn append_journal_audit(
        &self,
        journal_id: i64,
        entry: &NewAuditEntry,
    ) -> Result<i64, StoreError> {
        self.with_conn(|conn| audit::append_journal_audit(conn, journal_id, entry))
    }

    /// 監査ログを追記順（id 昇順）で返す。
    ///
    /// # Errors
    ///
    /// クエリに失敗、または保存された `action` が不正な場合。
    pub fn journal_audit(&self, journal_id: i64) -> Result<Vec<AuditLogRow>, StoreError> {
        self.with_conn(|conn| audit::journal_audit(conn, journal_id))
    }

    /// 全テーブルの `JSON` エクスポートを返す。
    ///
    /// # Errors
    ///
    /// クエリに失敗、`REAL` / BLOB が混入した、または `JSON` 化に失敗した場合。
    pub fn export_json(&self) -> Result<String, StoreError> {
        self.with_conn(export::export_json)
    }

    /// 1 テーブルの `CSV` エクスポートを返す。
    ///
    /// # Errors
    ///
    /// テーブルが存在しない・不正、クエリに失敗、`REAL` / BLOB が混入した場合。
    pub fn export_table_csv(&self, table: &str) -> Result<String, StoreError> {
        self.with_conn(|conn| export::export_table_csv(conn, table))
    }

    /// 正規化 `CSV` を為替レートとして取り込む（全行成功か全ロールバック）。
    ///
    /// # Errors
    ///
    /// `CSV` の解析・検証エラー、既存レートとの衝突、または `SQLite` のエラー。
    pub fn import_fx_rates_csv(
        &self,
        csv: &str,
        meta: &ImportMeta,
    ) -> Result<ImportSummary, StoreError> {
        let mut guard = self.lock();
        crate::fx::import_rates_csv(&mut guard, csv, meta)
    }

    /// 会計年度を作る（状態は `open`）。
    ///
    /// # Errors
    ///
    /// 既に存在する場合は [`StoreError::FiscalYearAlreadyExists`]。
    pub fn create_fiscal_year(&self, year: TaxYear) -> Result<FiscalYear, StoreError> {
        self.with_conn(|conn| crate::ledger::create_fiscal_year(conn, year))
    }

    /// 会計年度を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_fiscal_year(&self, year: TaxYear) -> Result<Option<FiscalYear>, StoreError> {
        self.with_conn(|conn| crate::ledger::get_fiscal_year(conn, year))
    }

    /// 会計年度の一覧を年昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_fiscal_years(&self) -> Result<Vec<FiscalYear>, StoreError> {
        self.with_conn(crate::ledger::list_fiscal_years)
    }

    /// 会計年度の状態を変更する。
    ///
    /// # Errors
    ///
    /// 会計年度が存在しない場合は [`StoreError::FiscalYearNotFound`]。
    pub fn set_fiscal_year_status(
        &self,
        year: TaxYear,
        status: FiscalYearStatus,
    ) -> Result<FiscalYear, StoreError> {
        self.with_conn(|conn| crate::ledger::set_fiscal_year_status(conn, year, status))
    }

    /// 勘定科目を登録する。
    ///
    /// # Errors
    ///
    /// 検証失敗は [`StoreError::Ledger`]、既存コードは [`StoreError::AccountAlreadyExists`]。
    pub fn insert_account(&self, account: &Account) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::ledger::insert_account(conn, account))
    }

    /// 勘定科目名を変更する。
    ///
    /// # Errors
    ///
    /// 存在しない場合は [`StoreError::AccountNotFound`]、検証失敗は [`StoreError::Ledger`]。
    pub fn update_account_name(&self, code: &str, name: &str) -> Result<Account, StoreError> {
        self.with_conn(|conn| crate::ledger::update_account_name(conn, code, name))
    }

    /// 勘定科目を削除する。
    ///
    /// # Errors
    ///
    /// 存在しない場合は [`StoreError::AccountNotFound`]、参照中は [`StoreError::AccountInUse`]。
    pub fn delete_account(&self, code: &str) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::ledger::delete_account(conn, code))
    }

    /// 勘定科目を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_account(&self, code: &str) -> Result<Option<Account>, StoreError> {
        self.with_conn(|conn| crate::ledger::get_account(conn, code))
    }

    /// 勘定科目の一覧をコード昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.with_conn(crate::ledger::list_accounts)
    }

    /// 指定年度の期首残高を一括置換する。
    ///
    /// # Errors
    ///
    /// 会計年度が無い・閉じている、検証失敗、科目が無い場合。
    pub fn set_opening_balances(
        &self,
        year: TaxYear,
        balances: &[OpeningBalance],
    ) -> Result<(), StoreError> {
        let mut guard = self.lock();
        crate::ledger::set_opening_balances(&mut guard, year, balances)
    }

    /// 指定年度の期首残高を科目コード昇順で返す。
    ///
    /// # Errors
    ///
    /// 会計年度が存在しない場合は [`StoreError::FiscalYearNotFound`]。
    pub fn list_opening_balances(&self, year: TaxYear) -> Result<Vec<OpeningBalance>, StoreError> {
        self.with_conn(|conn| crate::ledger::list_opening_balances(conn, year))
    }

    /// 仕訳を作成する。
    ///
    /// # Errors
    ///
    /// 会計年度が無い・閉じている、検証失敗、`content_hash` の重複、`SQLite` エラー。
    pub fn create_journal(&self, input: &NewJournal) -> Result<Journal, StoreError> {
        let mut guard = self.lock();
        crate::ledger::create_journal(&mut guard, input)
    }

    /// 仕訳を更新し、監査ログを同一トランザクションで追記する。
    ///
    /// # Errors
    ///
    /// 仕訳が無い、会計年度が閉じている、検証失敗、`content_hash` の重複、`SQLite` エラー。
    pub fn update_journal(
        &self,
        id: i64,
        input: &NewJournal,
        reason: Option<&str>,
    ) -> Result<Journal, StoreError> {
        let mut guard = self.lock();
        crate::ledger::update_journal(&mut guard, id, input, reason)
    }

    /// 仕訳を削除し、監査ログを同一トランザクションで追記する。
    ///
    /// # Errors
    ///
    /// 仕訳が無い、会計年度が閉じている、`SQLite` エラー。
    pub fn delete_journal(&self, id: i64, reason: Option<&str>) -> Result<(), StoreError> {
        let mut guard = self.lock();
        crate::ledger::delete_journal(&mut guard, id, reason)
    }

    /// 仕訳を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_journal(&self, id: i64) -> Result<Option<Journal>, StoreError> {
        self.with_conn(|conn| crate::ledger::get_journal(conn, id))
    }

    /// 指定年度の仕訳を日付昇順・ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// 会計年度が無い、または保存値が不正な場合。
    pub fn list_journals(&self, year: TaxYear) -> Result<Vec<Journal>, StoreError> {
        self.with_conn(|conn| crate::ledger::list_journals(conn, year))
    }

    /// 仕訳帳を返す。
    ///
    /// # Errors
    ///
    /// 会計年度が無い、または保存値が不正な場合。
    pub fn journal_book(&self, year: TaxYear) -> Result<JournalBook, StoreError> {
        self.with_conn(|conn| crate::ledger::journal_book(conn, year))
    }

    /// 総勘定元帳（1 科目）を返す。
    ///
    /// # Errors
    ///
    /// 会計年度が無い、科目が無い、または保存値が不正な場合。
    pub fn general_ledger(
        &self,
        year: TaxYear,
        account_code: &str,
    ) -> Result<GeneralLedger, StoreError> {
        self.with_conn(|conn| crate::ledger::general_ledger(conn, year, account_code))
    }

    /// 残高試算表を返す。
    ///
    /// # Errors
    ///
    /// 会計年度が無い、または保存値が不正な場合。
    pub fn trial_balance(&self, year: TaxYear) -> Result<TrialBalance, StoreError> {
        self.with_conn(|conn| crate::ledger::trial_balance(conn, year))
    }

    /// 損益計算書を返す。
    ///
    /// # Errors
    ///
    /// 会計年度が無い、または保存値が不正な場合。
    pub fn profit_and_loss(&self, year: TaxYear) -> Result<ProfitAndLoss, StoreError> {
        self.with_conn(|conn| crate::ledger::profit_and_loss(conn, year))
    }

    /// 貸借対照表を返す。
    ///
    /// # Errors
    ///
    /// 会計年度が無い、または保存値が不正な場合。
    pub fn balance_sheet(&self, year: TaxYear) -> Result<BalanceSheet, StoreError> {
        self.with_conn(|conn| crate::ledger::balance_sheet(conn, year))
    }

    /// 固定資産を作成する。
    ///
    /// # Errors
    ///
    /// 入力検証失敗、少額特例の上限超過、勘定科目の不整合、`SQLite` エラー。
    pub fn create_fixed_asset(&self, input: &NewFixedAsset) -> Result<FixedAsset, StoreError> {
        let mut guard = self.lock();
        crate::ledger::create_fixed_asset(&mut guard, input)
    }

    /// 固定資産を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_fixed_asset(&self, id: i64) -> Result<Option<FixedAsset>, StoreError> {
        self.with_conn(|conn| crate::ledger::get_fixed_asset(conn, id))
    }

    /// 固定資産の一覧を ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_fixed_assets(&self) -> Result<Vec<FixedAsset>, StoreError> {
        self.with_conn(crate::ledger::list_fixed_assets)
    }

    /// 固定資産を更新する。
    ///
    /// # Errors
    ///
    /// 資産が無い、記帳済み償却費がある、入力検証失敗、`SQLite` エラー。
    pub fn update_fixed_asset(
        &self,
        id: i64,
        input: &NewFixedAsset,
    ) -> Result<FixedAsset, StoreError> {
        let mut guard = self.lock();
        crate::ledger::update_fixed_asset(&mut guard, id, input)
    }

    /// 固定資産を削除する。
    ///
    /// # Errors
    ///
    /// 資産が無い、償却エントリがある、`SQLite` エラー。
    pub fn delete_fixed_asset(&self, id: i64) -> Result<(), StoreError> {
        let mut guard = self.lock();
        crate::ledger::delete_fixed_asset(&mut guard, id)
    }

    /// 資産の償却スケジュールを返す。
    ///
    /// # Errors
    ///
    /// 資産が無い、計算が失敗した場合。
    pub fn depreciation_schedule(
        &self,
        asset_id: i64,
        through_year: TaxYear,
    ) -> Result<Vec<DepreciationEntry>, StoreError> {
        self.with_conn(|conn| crate::ledger::depreciation_schedule(conn, asset_id, through_year))
    }

    /// 指定年度の記帳済み償却費を返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_depreciation_posts(
        &self,
        year: TaxYear,
    ) -> Result<Vec<DepreciationPost>, StoreError> {
        self.with_conn(|conn| crate::ledger::list_depreciation_posts(conn, year))
    }

    /// 対象年の未記帳の償却費を資産ごとに仕訳化する。
    ///
    /// # Errors
    ///
    /// 会計年度が無い・閉じている、検証失敗、記帳済み償却費との競合、`SQLite` エラー。
    pub fn post_depreciation(&self, year: TaxYear) -> Result<DepreciationPostSummary, StoreError> {
        let mut guard = self.lock();
        crate::ledger::post_depreciation(&mut guard, year)
    }

    /// 帳簿全体を検査して結果を返す。
    ///
    /// # Errors
    ///
    /// 読み取り・`PRAGMA` 実行・保存値の変換に失敗した場合。
    pub fn verify_ledger(&self) -> Result<VerificationReport, StoreError> {
        self.with_conn(crate::ledger::verify_ledger)
    }

    /// 証券口座を登録する。
    ///
    /// # Errors
    ///
    /// 入力検証失敗、重複、`SQLite` エラー。
    pub fn insert_securities_account(
        &self,
        input: &NewSecuritiesAccount,
    ) -> Result<SecuritiesAccount, StoreError> {
        self.with_conn(|conn| crate::securities::insert_account(conn, input))
    }

    /// 証券口座を削除する。
    ///
    /// # Errors
    ///
    /// 口座が無い、参照中、`SQLite` エラー。
    pub fn delete_securities_account(&self, id: i64) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_account(conn, id))
    }

    /// 証券口座を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_securities_account(&self, id: i64) -> Result<Option<SecuritiesAccount>, StoreError> {
        self.with_conn(|conn| crate::securities::get_account(conn, id))
    }

    /// 証券口座の一覧を ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_securities_accounts(&self) -> Result<Vec<SecuritiesAccount>, StoreError> {
        self.with_conn(crate::securities::list_accounts)
    }

    /// 銘柄を登録する。
    ///
    /// # Errors
    ///
    /// 入力検証失敗、重複、`SQLite` エラー。
    pub fn insert_securities_instrument(
        &self,
        input: &NewSecuritiesInstrument,
    ) -> Result<SecuritiesInstrument, StoreError> {
        self.with_conn(|conn| crate::securities::insert_instrument(conn, input))
    }

    /// 銘柄を削除する。
    ///
    /// # Errors
    ///
    /// 銘柄が無い、参照中、`SQLite` エラー。
    pub fn delete_securities_instrument(&self, id: i64) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_instrument(conn, id))
    }

    /// 銘柄を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_securities_instrument(
        &self,
        id: i64,
    ) -> Result<Option<SecuritiesInstrument>, StoreError> {
        self.with_conn(|conn| crate::securities::get_instrument(conn, id))
    }

    /// 銘柄の一覧を ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_securities_instruments(&self) -> Result<Vec<SecuritiesInstrument>, StoreError> {
        self.with_conn(crate::securities::list_instruments)
    }

    /// 証券取引を登録する（検証・円換算のうえ円換算額を固定）。
    ///
    /// # Errors
    ///
    /// 口座・銘柄が無い、検証失敗、`SQLite` エラー。
    pub fn insert_securities_transaction(
        &self,
        input: &NewSecuritiesTransaction,
    ) -> Result<SecuritiesTransaction, StoreError> {
        self.with_conn(|conn| crate::securities::insert_transaction(conn, input))
    }

    /// 証券取引を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_securities_transaction(
        &self,
        id: i64,
    ) -> Result<Option<SecuritiesTransaction>, StoreError> {
        self.with_conn(|conn| crate::securities::get_transaction(conn, id))
    }

    /// 証券取引の一覧を日付・ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_securities_transactions(&self) -> Result<Vec<SecuritiesTransaction>, StoreError> {
        self.with_conn(crate::securities::list_transactions)
    }

    /// 証券取引を削除する。
    ///
    /// # Errors
    ///
    /// 取引が無い、`SQLite` エラー。
    pub fn delete_securities_transaction(&self, id: i64) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_transaction(conn, id))
    }

    /// 証券収益を登録する（検証・円換算のうえ円換算額を固定）。
    ///
    /// # Errors
    ///
    /// 口座・銘柄が無い、検証失敗、`SQLite` エラー。
    pub fn insert_securities_income(
        &self,
        input: &NewSecuritiesIncome,
    ) -> Result<SecuritiesIncome, StoreError> {
        self.with_conn(|conn| crate::securities::insert_income(conn, input))
    }

    /// 証券収益を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_securities_income(&self, id: i64) -> Result<Option<SecuritiesIncome>, StoreError> {
        self.with_conn(|conn| crate::securities::get_income(conn, id))
    }

    /// 証券収益の一覧を支払日・ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_securities_income(&self) -> Result<Vec<SecuritiesIncome>, StoreError> {
        self.with_conn(crate::securities::list_income)
    }

    /// 証券収益を削除する。
    ///
    /// # Errors
    ///
    /// 収益が無い、`SQLite` エラー。
    pub fn delete_securities_income(&self, id: i64) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_income(conn, id))
    }

    /// RSU 受給を登録する（検証・円換算のうえ円換算額を固定）。
    ///
    /// # Errors
    ///
    /// 口座・銘柄が無い、検証失敗、`SQLite` エラー。
    pub fn insert_rsu_vest(&self, input: &NewRsuVest) -> Result<RsuVest, StoreError> {
        self.with_conn(|conn| crate::securities::insert_rsu_vest(conn, input))
    }

    /// RSU 受給を取得する。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn get_rsu_vest(&self, id: i64) -> Result<Option<RsuVest>, StoreError> {
        self.with_conn(|conn| crate::securities::get_rsu_vest(conn, id))
    }

    /// RSU 受給の一覧を権利確定日・ID 昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_rsu_vests(&self) -> Result<Vec<RsuVest>, StoreError> {
        self.with_conn(crate::securities::list_rsu_vests)
    }

    /// RSU 受給を削除する。
    ///
    /// # Errors
    ///
    /// RSU 受給が無い、`SQLite` エラー。
    pub fn delete_rsu_vest(&self, id: i64) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_rsu_vest(conn, id))
    }

    /// 繰越損失の残高一覧を年昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_securities_carryovers(
        &self,
    ) -> Result<Vec<choai_core::securities::CarryoverLoss>, StoreError> {
        self.with_conn(crate::securities::list_loss_carryovers)
    }

    /// 繰越損失の残高を登録・更新する（年分キー）。
    ///
    /// # Errors
    ///
    /// 金額が正でない、`SQLite` エラー。
    pub fn upsert_securities_carryover(
        &self,
        loss: &choai_core::securities::CarryoverLoss,
    ) -> Result<choai_core::securities::CarryoverLoss, StoreError> {
        self.with_conn(|conn| crate::securities::upsert_loss_carryover(conn, loss))
    }

    /// 繰越損失の残高を削除する。
    ///
    /// # Errors
    ///
    /// 残高が無い、`SQLite` エラー。
    pub fn delete_securities_carryover(&self, year: i32) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_loss_carryover(conn, year))
    }
}
