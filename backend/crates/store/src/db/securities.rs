use super::Db;
use crate::error::StoreError;
use choai_core::securities::{
    NewRsuVest, NewSecuritiesAccount, NewSecuritiesIncome, NewSecuritiesInstrument,
    NewSecuritiesTransaction, RsuVest, SecuritiesAccount, SecuritiesIncome, SecuritiesInstrument,
    SecuritiesTransaction,
};

impl Db {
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

    /// 外国税額控除の繰越残高一覧を年昇順で返す。
    ///
    /// # Errors
    ///
    /// クエリまたは保存値の変換に失敗した場合。
    pub fn list_foreign_tax_carryovers(
        &self,
    ) -> Result<Vec<choai_core::tax::ForeignTaxCarryover>, StoreError> {
        self.with_conn(crate::securities::list_foreign_tax_carryovers)
    }

    /// 外国税額控除の繰越残高を登録・更新する（年分キー）。
    ///
    /// # Errors
    ///
    /// 金額が負・全項目 0、`SQLite` エラー。
    pub fn upsert_foreign_tax_carryover(
        &self,
        carryover: &choai_core::tax::ForeignTaxCarryover,
    ) -> Result<choai_core::tax::ForeignTaxCarryover, StoreError> {
        self.with_conn(|conn| crate::securities::upsert_foreign_tax_carryover(conn, carryover))
    }

    /// 外国税額控除の繰越残高を削除する。
    ///
    /// # Errors
    ///
    /// 残高が無い、`SQLite` エラー。
    pub fn delete_foreign_tax_carryover(&self, year: i32) -> Result<(), StoreError> {
        self.with_conn(|conn| crate::securities::delete_foreign_tax_carryover(conn, year))
    }
}
