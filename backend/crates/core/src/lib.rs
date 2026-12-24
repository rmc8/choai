//! `choai` の共通ドメイン型。
//!
//! 金額（円・外貨）、端数処理、為替レート、会計年、出典メタデータを提供する。
//! IO・DB・ネットワークを持たない純粋なクレート。
//!
//! # 例
//!
//! ```rust
//! use choai_core::{Currency, ExchangeRate, FxAmount, Yen, floor_to};
//!
//! assert_eq!(floor_to(Yen::new(1_500), 1_000).unwrap(), Yen::new(1_000));
//! let rate = ExchangeRate::new(Currency::Usd, Currency::Jpy, 15_025, 100).unwrap();
//! let yen = rate
//!     .convert_floor(FxAmount::new(Currency::Usd, 10_000))
//!     .unwrap()
//!     .as_yen()
//!     .unwrap();
//! assert_eq!(yen, Yen::new(15_025));
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::float_arithmetic)]

mod currency;
mod date;
mod error;
mod exchange_rate;
mod fx;
mod money;
mod rounding;
mod source;
mod tax_year;

pub use currency::{Currency, FxAmount};
pub use date::IsoDate;
pub use error::KernelError;
pub use exchange_rate::ExchangeRate;
pub use fx::{
    FxError, FxRate, FxRounding, NewFxRate, RateCsvRow, RateKind, RateOrigin, RateRequest,
    RateSelection, convert_to_jpy, parse_rates_csv, select_rate, ttm_from_tts_ttb,
};
pub use money::Yen;
pub use rounding::{ceil_to, floor_to, mul_div_ceil, mul_div_floor};
pub use source::SourceRef;
pub use tax_year::TaxYear;
