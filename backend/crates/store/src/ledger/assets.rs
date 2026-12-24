use rusqlite::{Connection, OptionalExtension, Transaction};

use choai_core::ledger::assets::{
    AssetClass, DepreciationEntry, DepreciationMethod, DepreciationPost, DepreciationPostSummary,
    ExpensePolicy, FixedAsset, NewFixedAsset, PostedDepreciation, depreciation_for_year,
    validate_asset, validate_small_special_limit,
};
use choai_core::{
    IsoDate, JournalLine, NewJournal, Side, TaxCategory, TaxYear, Yen, fiscal_year_bounds,
};

use crate::error::StoreError;
use crate::ledger::fiscal_years;
use crate::ledger::journals::insert_journal_tx;
use crate::ledger::parse_tax_year;

type AssetRow = (
    i64,
    String,
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<String>,
    String,
    i64,
    i64,
    String,
    Option<String>,
    String,
);

type PostRow = (
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    Option<String>,
    i64,
    String,
    Option<i64>,
);

const ASSET_SELECT: &str =
    "SELECT id, name, asset_class, acquisition_date, service_start_date, acquisition_cost,
            useful_life_years, depreciation_method, expense_policy, is_short_life,
            is_for_leasing, asset_account_code, accumulated_depreciation_account_code,
            depreciation_expense_account_code
     FROM fixed_assets";

const POST_SELECT: &str =
    "SELECT asset_id, fiscal_year, opening_book_value, depreciation, closing_book_value,
            months_used, method_applied, switched_to_revised, policy, journal_id
     FROM depreciation_entries";

fn asset_row(row: &rusqlite::Row<'_>) -> Result<AssetRow, rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
        row.get(10)?,
        row.get(11)?,
        row.get(12)?,
        row.get(13)?,
    ))
}

fn post_row(row: &rusqlite::Row<'_>) -> Result<PostRow, rusqlite::Error> {
    Ok((
        row.get(0)?,
        row.get(1)?,
        row.get(2)?,
        row.get(3)?,
        row.get(4)?,
        row.get(5)?,
        row.get(6)?,
        row.get(7)?,
        row.get(8)?,
        row.get(9)?,
    ))
}

fn parse_date(value: &str) -> Result<IsoDate, StoreError> {
    IsoDate::new(value).map_err(|err| StoreError::InvalidData(err.to_string()))
}

fn parse_asset_class(value: &str) -> Result<AssetClass, StoreError> {
    AssetClass::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid asset class: {value}")))
}

fn parse_method(value: Option<&str>) -> Result<Option<DepreciationMethod>, StoreError> {
    value
        .map(|value| {
            DepreciationMethod::parse(value).ok_or_else(|| {
                StoreError::InvalidData(format!("invalid depreciation method: {value}"))
            })
        })
        .transpose()
}

fn parse_policy(value: &str) -> Result<ExpensePolicy, StoreError> {
    ExpensePolicy::parse(value)
        .ok_or_else(|| StoreError::InvalidData(format!("invalid expense policy: {value}")))
}

fn build_asset(row: AssetRow) -> Result<FixedAsset, StoreError> {
    let (
        id,
        name,
        asset_class,
        acquisition_date,
        service_start_date,
        acquisition_cost,
        useful_life_years,
        depreciation_method,
        expense_policy,
        is_short_life,
        is_for_leasing,
        asset_account_code,
        accumulated_depreciation_account_code,
        depreciation_expense_account_code,
    ) = row;
    let useful_life_years = useful_life_years
        .map(|value| {
            u16::try_from(value)
                .map_err(|_| StoreError::InvalidData(format!("invalid useful life: {value}")))
        })
        .transpose()?;
    Ok(FixedAsset {
        id,
        name,
        class: parse_asset_class(&asset_class)?,
        acquisition_date: parse_date(&acquisition_date)?,
        service_start_date: parse_date(&service_start_date)?,
        acquisition_cost: Yen::new(acquisition_cost),
        useful_life_years,
        method: parse_method(depreciation_method.as_deref())?,
        policy: parse_policy(&expense_policy)?,
        is_short_life: is_short_life != 0,
        is_for_leasing: is_for_leasing != 0,
        asset_account_code,
        accumulated_depreciation_account_code,
        depreciation_expense_account_code,
    })
}

fn build_post(row: PostRow) -> Result<DepreciationPost, StoreError> {
    let (
        asset_id,
        fiscal_year,
        opening_book_value,
        depreciation,
        closing_book_value,
        months_used,
        method_applied,
        switched_to_revised,
        policy,
        journal_id,
    ) = row;
    let months_used = u8::try_from(months_used)
        .map_err(|_| StoreError::InvalidData(format!("invalid months_used: {months_used}")))?;
    Ok(DepreciationPost {
        entry: DepreciationEntry {
            asset_id,
            fiscal_year: parse_tax_year(fiscal_year)?,
            opening_book_value: Yen::new(opening_book_value),
            depreciation: Yen::new(depreciation),
            closing_book_value: Yen::new(closing_book_value),
            months_used,
            method_applied: parse_method(method_applied.as_deref())?,
            switched_to_revised: switched_to_revised != 0,
            policy: parse_policy(&policy)?,
        },
        journal_id,
    })
}

fn from_input(id: i64, input: &NewFixedAsset) -> FixedAsset {
    FixedAsset {
        id,
        name: input.name.clone(),
        class: input.class,
        acquisition_date: input.acquisition_date.clone(),
        service_start_date: input.service_start_date.clone(),
        acquisition_cost: input.acquisition_cost,
        useful_life_years: input.useful_life_years,
        method: input.method,
        policy: input.policy,
        is_short_life: input.is_short_life,
        is_for_leasing: input.is_for_leasing,
        asset_account_code: input.asset_account_code.clone(),
        accumulated_depreciation_account_code: input.accumulated_depreciation_account_code.clone(),
        depreciation_expense_account_code: input.depreciation_expense_account_code.clone(),
    }
}

fn service_tax_year(input: &NewFixedAsset) -> Result<TaxYear, StoreError> {
    parse_tax_year(i64::from(input.service_start_date.year()))
}

fn validate_small_special_for_candidate(
    conn: &Connection,
    input: &NewFixedAsset,
    replace_id: Option<i64>,
) -> Result<(), StoreError> {
    if input.policy != ExpensePolicy::SmallBusinessSpecial {
        return Ok(());
    }
    let mut assets = list_fixed_assets(conn)?;
    if let Some(id) = replace_id {
        assets.retain(|asset| asset.id != id);
    }
    assets.push(from_input(replace_id.unwrap_or(0), input));
    validate_small_special_limit(&assets, service_tax_year(input)?)?;
    Ok(())
}

fn insert_asset(conn: &Connection, input: &NewFixedAsset) -> Result<i64, StoreError> {
    conn.execute(
        "INSERT INTO fixed_assets
           (name, asset_class, acquisition_date, service_start_date, acquisition_cost,
            useful_life_years, depreciation_method, expense_policy, is_short_life,
            is_for_leasing, asset_account_code, accumulated_depreciation_account_code,
            depreciation_expense_account_code)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        rusqlite::params![
            input.name,
            input.class.as_str(),
            input.acquisition_date.as_str(),
            input.service_start_date.as_str(),
            input.acquisition_cost.as_i64(),
            input.useful_life_years.map(i64::from),
            input.method.map(DepreciationMethod::as_str),
            input.policy.as_str(),
            i64::from(input.is_short_life),
            i64::from(input.is_for_leasing),
            input.asset_account_code,
            input.accumulated_depreciation_account_code.as_deref(),
            input.depreciation_expense_account_code,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 固定資産を作成する。少額特例は同一業務供用年の合計を検証する。
///
/// # Errors
///
/// 入力検証失敗、少額特例の上限超過、勘定科目の不整合、`SQLite` エラー。
pub fn create_fixed_asset(
    conn: &mut Connection,
    input: &NewFixedAsset,
) -> Result<FixedAsset, StoreError> {
    let tx = conn.transaction()?;
    let accounts = crate::ledger::list_accounts(&tx)?;
    validate_asset(input, &accounts)?;
    validate_small_special_for_candidate(&tx, input, None)?;
    let id = insert_asset(&tx, input)?;
    let asset = get_fixed_asset(&tx, id)?.ok_or(StoreError::AssetNotFound(id))?;
    tx.commit()?;
    Ok(asset)
}

/// 固定資産を取得する。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn get_fixed_asset(conn: &Connection, id: i64) -> Result<Option<FixedAsset>, StoreError> {
    let row = conn
        .query_row(&format!("{ASSET_SELECT} WHERE id = ?1"), [id], asset_row)
        .optional()?;
    row.map(build_asset).transpose()
}

/// 固定資産の一覧を ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_fixed_assets(conn: &Connection) -> Result<Vec<FixedAsset>, StoreError> {
    let mut stmt = conn.prepare(&format!("{ASSET_SELECT} ORDER BY id"))?;
    let rows = stmt.query_map([], asset_row)?;
    let mut result = Vec::new();
    for row in rows {
        result.push(build_asset(row?)?);
    }
    Ok(result)
}

/// 固定資産を更新する。記帳済みの償却費がある場合は拒否する。
///
/// # Errors
///
/// 資産が無い、記帳済み償却費がある、入力検証失敗、少額特例の上限超過、`SQLite` エラー。
pub fn update_fixed_asset(
    conn: &mut Connection,
    id: i64,
    input: &NewFixedAsset,
) -> Result<FixedAsset, StoreError> {
    let tx = conn.transaction()?;
    if get_fixed_asset(&tx, id)?.is_none() {
        return Err(StoreError::AssetNotFound(id));
    }
    let entry_count: i64 = tx.query_row(
        "SELECT COUNT(*) FROM depreciation_entries WHERE asset_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    if entry_count > 0 {
        return Err(StoreError::AssetPosted(id));
    }
    let accounts = crate::ledger::list_accounts(&tx)?;
    validate_asset(input, &accounts)?;
    validate_small_special_for_candidate(&tx, input, Some(id))?;
    tx.execute(
        "UPDATE fixed_assets SET
           name = ?1, asset_class = ?2, acquisition_date = ?3, service_start_date = ?4,
           acquisition_cost = ?5, useful_life_years = ?6, depreciation_method = ?7,
           expense_policy = ?8, is_short_life = ?9, is_for_leasing = ?10,
           asset_account_code = ?11, accumulated_depreciation_account_code = ?12,
           depreciation_expense_account_code = ?13,
           updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
         WHERE id = ?14",
        rusqlite::params![
            input.name,
            input.class.as_str(),
            input.acquisition_date.as_str(),
            input.service_start_date.as_str(),
            input.acquisition_cost.as_i64(),
            input.useful_life_years.map(i64::from),
            input.method.map(DepreciationMethod::as_str),
            input.policy.as_str(),
            i64::from(input.is_short_life),
            i64::from(input.is_for_leasing),
            input.asset_account_code,
            input.accumulated_depreciation_account_code.as_deref(),
            input.depreciation_expense_account_code,
            id,
        ],
    )?;
    let updated = get_fixed_asset(&tx, id)?.ok_or(StoreError::AssetNotFound(id))?;
    tx.commit()?;
    Ok(updated)
}

/// 固定資産を削除する。償却エントリがある場合は拒否する。
///
/// # Errors
///
/// 資産が無い、償却エントリがある、`SQLite` エラー。
pub fn delete_fixed_asset(conn: &mut Connection, id: i64) -> Result<(), StoreError> {
    let tx = conn.transaction()?;
    if get_fixed_asset(&tx, id)?.is_none() {
        return Err(StoreError::AssetNotFound(id));
    }
    let entry_count: i64 = tx.query_row(
        "SELECT COUNT(*) FROM depreciation_entries WHERE asset_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    if entry_count > 0 {
        return Err(StoreError::AssetInUse(id));
    }
    tx.execute("DELETE FROM fixed_assets WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// 資産の償却スケジュールを返す。
///
/// # Errors
///
/// 資産が無い、計算が失敗した場合。
pub fn depreciation_schedule(
    conn: &Connection,
    asset_id: i64,
    through_year: TaxYear,
) -> Result<Vec<DepreciationEntry>, StoreError> {
    let asset = get_fixed_asset(conn, asset_id)?.ok_or(StoreError::AssetNotFound(asset_id))?;
    Ok(choai_core::ledger::assets::depreciation_schedule(
        &asset,
        through_year,
    )?)
}

pub(crate) fn list_all_depreciation_posts(
    conn: &Connection,
) -> Result<Vec<DepreciationPost>, StoreError> {
    let mut stmt = conn.prepare(&format!("{POST_SELECT} ORDER BY asset_id, fiscal_year"))?;
    let rows = stmt.query_map([], post_row)?;
    let mut result = Vec::new();
    for row in rows {
        result.push(build_post(row?)?);
    }
    Ok(result)
}

/// 指定年度の記帳済み償却費を資産 ID 昇順で返す。
///
/// # Errors
///
/// クエリまたは保存値の変換に失敗した場合。
pub fn list_depreciation_posts(
    conn: &Connection,
    year: TaxYear,
) -> Result<Vec<DepreciationPost>, StoreError> {
    let mut stmt = conn.prepare(&format!(
        "{POST_SELECT} WHERE fiscal_year = ?1 ORDER BY asset_id"
    ))?;
    let rows = stmt.query_map([year.year()], post_row)?;
    let mut result = Vec::new();
    for row in rows {
        result.push(build_post(row?)?);
    }
    Ok(result)
}

fn get_depreciation_post(
    conn: &Connection,
    asset_id: i64,
    year: TaxYear,
) -> Result<Option<DepreciationPost>, StoreError> {
    let row = conn
        .query_row(
            &format!("{POST_SELECT} WHERE asset_id = ?1 AND fiscal_year = ?2"),
            rusqlite::params![asset_id, year.year()],
            post_row,
        )
        .optional()?;
    row.map(build_post).transpose()
}

fn insert_post(
    tx: &Transaction<'_>,
    entry: &DepreciationEntry,
    journal_id: i64,
) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO depreciation_entries
           (asset_id, fiscal_year, opening_book_value, depreciation, closing_book_value,
            months_used, method_applied, switched_to_revised, policy, journal_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            entry.asset_id,
            entry.fiscal_year.year(),
            entry.opening_book_value.as_i64(),
            entry.depreciation.as_i64(),
            entry.closing_book_value.as_i64(),
            i64::from(entry.months_used),
            entry.method_applied.map(DepreciationMethod::as_str),
            i64::from(entry.switched_to_revised),
            entry.policy.as_str(),
            journal_id,
        ],
    )?;
    Ok(())
}

/// 対象年の未記帳の償却費を資産ごとに仕訳化する。
///
/// 年度は `open` であること。全資産を 1 トランザクションで処理し、失敗時は全ロールバックする。
/// 既に有効な仕訳が紐づく資産はスキップする。
///
/// # Errors
///
/// 会計年度が無い・閉じている、勘定科目・資産の検証失敗、記帳済み償却費との競合、`SQLite` エラー。
pub fn post_depreciation(
    conn: &mut Connection,
    year: TaxYear,
) -> Result<DepreciationPostSummary, StoreError> {
    let tx = conn.transaction()?;
    fiscal_years::ensure_open(&tx, year)?;
    let accounts = crate::ledger::list_accounts(&tx)?;
    let assets = list_fixed_assets(&tx)?;
    let journal_date = fiscal_year_bounds(year)?.1;
    let mut posted = Vec::new();
    let mut skipped = 0_usize;
    let mut total = Yen::ZERO;

    for asset in assets {
        let Some(entry) = depreciation_for_year(&asset, year)? else {
            continue;
        };
        if entry.depreciation.as_i64() <= 0 {
            continue;
        }
        let existing = get_depreciation_post(&tx, asset.id, year)?;
        if existing
            .as_ref()
            .is_some_and(|post| post.journal_id.is_some())
        {
            skipped += 1;
            continue;
        }
        if let Some(post) = &existing
            && post.entry != entry
        {
            return Err(StoreError::DepreciationConflict {
                asset_id: asset.id,
                fiscal_year: year.year(),
            });
        }
        validate_asset(&asset.to_new(), &accounts)?;

        let credit_code = asset
            .accumulated_depreciation_account_code
            .clone()
            .unwrap_or_else(|| asset.asset_account_code.clone());
        let input = NewJournal {
            date: journal_date.clone(),
            description: format!("減価償却 #{} {}", asset.id, asset.name),
            counterparty: None,
            source: "fixed_asset".to_owned(),
            lines: vec![
                JournalLine {
                    side: Side::Debit,
                    account_code: asset.depreciation_expense_account_code.clone(),
                    amount: entry.depreciation,
                    tax_category: TaxCategory::OutOfScope,
                },
                JournalLine {
                    side: Side::Credit,
                    account_code: credit_code,
                    amount: entry.depreciation,
                    tax_category: TaxCategory::OutOfScope,
                },
            ],
        };
        let journal = insert_journal_tx(&tx, &input)?;
        match existing {
            Some(_) => {
                tx.execute(
                    "UPDATE depreciation_entries
                     SET journal_id = ?1, posted_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
                     WHERE asset_id = ?2 AND fiscal_year = ?3",
                    rusqlite::params![journal.id, asset.id, year.year()],
                )?;
            }
            None => insert_post(&tx, &entry, journal.id)?,
        }
        posted.push(PostedDepreciation {
            asset_id: asset.id,
            fiscal_year: year,
            journal_id: journal.id,
            depreciation: entry.depreciation,
        });
        total = total
            .checked_add(entry.depreciation)
            .map_err(|err| StoreError::Ledger(choai_core::LedgerError::Kernel(err)))?;
    }

    tx.commit()?;
    Ok(DepreciationPostSummary {
        posted,
        skipped,
        total_depreciation: total,
    })
}
