//! 固定資産台帳と減価償却（所得税・平成19年4月1日以後取得資産）。
//!
//! 率・上限・境界日は国税庁の公表資料と耐用年数省令（別表第八・第十）に基づく。
//! 金額は [`crate::Yen`]、日付は [`crate::IsoDate`] のみを使う。

mod depreciation;
mod rates;
mod types;
mod validate;
mod verify;

pub use depreciation::{
    DepreciationEntry, DepreciationPost, DepreciationPostSummary, PostedDepreciation,
    depreciation_for_year, depreciation_schedule, months_used_in_year,
};
pub use rates::{
    DepreciationRate, MAX_USEFUL_LIFE, MIN_USEFUL_LIFE, declining_balance_rate, straight_line_rate,
};
pub use types::{AssetClass, DepreciationMethod, ExpensePolicy, FixedAsset, NewFixedAsset};
pub use validate::{
    SMALL_AMOUNT_LIMIT, SMALL_SPECIAL_LIMIT, small_special_threshold, small_special_total,
    validate_asset, validate_small_special_limit,
};
pub use verify::verify_asset_records;
