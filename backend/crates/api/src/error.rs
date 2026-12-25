//! API のエラー型とエラー封筒。

use axum::Json;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use choai_core::securities::SecuritiesError;
use choai_core::tax::TaxError;
use choai_core::{FilingError, FxError, LedgerError};
use choai_store::StoreError;
use serde_json::Value;

use crate::dto::{ErrorBody, ErrorEnvelope};

/// API ハンドラのエラー。HTTP ステータスと封筒のコードに写像する。
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ApiError {
    /// 不正なリクエスト（JSON・パス・クエリ・日付形式など）。400。
    BadRequest(String),
    /// 認証なし・不正トークン。401。
    Unauthorized,
    /// リソースが存在しない。404。
    NotFound(String),
    /// 状態の競合（既存・使用中・締め切られた年度・重複ハッシュ）。409。
    Conflict(String),
    /// ドメインの検証エラー（貸借不一致・科目コード・取込の不正行等）。422。
    Validation {
        /// メッセージ。
        message: String,
        /// 詳細（任意）。
        details: Option<Value>,
    },
    /// リクエスト本文が大きすぎる。413。
    PayloadTooLarge,
    /// 予期しない内部エラー。500（詳細は返さない）。
    Internal,
}

impl ApiError {
    const fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Validation { .. } => StatusCode::UNPROCESSABLE_ENTITY,
            Self::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    const fn code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "invalid_request",
            Self::Unauthorized => "unauthorized",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::Validation { .. } => "validation_error",
            Self::PayloadTooLarge => "payload_too_large",
            Self::Internal => "internal_error",
        }
    }

    fn message(&self) -> String {
        match self {
            Self::BadRequest(message)
            | Self::NotFound(message)
            | Self::Conflict(message)
            | Self::Validation { message, .. } => message.clone(),
            Self::Unauthorized => "認証が必要です".to_owned(),
            Self::PayloadTooLarge => "リクエスト本文が大きすぎます".to_owned(),
            Self::Internal => "内部エラーが発生しました".to_owned(),
        }
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

impl std::error::Error for ApiError {}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let details = match &self {
            Self::Validation { details, .. } => details.clone(),
            _ => None,
        };
        let envelope = ErrorEnvelope {
            error: ErrorBody {
                code: self.code(),
                message: self.message(),
                details,
            },
        };
        let mut response = (status, Json(envelope)).into_response();
        if matches!(self, Self::Unauthorized) {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                header::HeaderValue::from_static("Bearer"),
            );
        }
        response
    }
}

impl From<LedgerError> for ApiError {
    fn from(value: LedgerError) -> Self {
        match value {
            LedgerError::AccountNotFound(code) => {
                Self::NotFound(format!("勘定科目が見つかりません: {code}"))
            }
            LedgerError::DuplicateAccountCode(code) => {
                Self::Conflict(format!("勘定科目コードが重複しています: {code}"))
            }
            other => Self::Validation {
                message: other.to_string(),
                details: None,
            },
        }
    }
}

impl From<TaxError> for ApiError {
    fn from(value: TaxError) -> Self {
        Self::Validation {
            message: value.to_string(),
            details: None,
        }
    }
}

impl From<SecuritiesError> for ApiError {
    fn from(value: SecuritiesError) -> Self {
        Self::Validation {
            message: value.to_string(),
            details: None,
        }
    }
}

impl From<FilingError> for ApiError {
    fn from(value: FilingError) -> Self {
        Self::Validation {
            message: value.to_string(),
            details: None,
        }
    }
}

impl From<FxError> for ApiError {
    fn from(value: FxError) -> Self {
        Self::Validation {
            message: value.to_string(),
            details: None,
        }
    }
}

impl From<StoreError> for ApiError {
    fn from(value: StoreError) -> Self {
        match value {
            StoreError::FiscalYearNotFound(year) => {
                Self::NotFound(format!("会計年度が見つかりません: {year}"))
            }
            StoreError::AccountNotFound(code) => {
                Self::NotFound(format!("勘定科目が見つかりません: {code}"))
            }
            StoreError::JournalNotFound(id) => {
                Self::NotFound(format!("仕訳が見つかりません: {id}"))
            }
            StoreError::AssetNotFound(id) => {
                Self::NotFound(format!("固定資産が見つかりません: {id}"))
            }
            StoreError::FiscalYearAlreadyExists(year) => {
                Self::Conflict(format!("会計年度は既に存在します: {year}"))
            }
            StoreError::FiscalYearClosed(year) => {
                Self::Conflict(format!("会計年度は締め切られています: {year}"))
            }
            StoreError::AccountAlreadyExists(code) => {
                Self::Conflict(format!("勘定科目は既に存在します: {code}"))
            }
            StoreError::AccountInUse(code) => {
                Self::Conflict(format!("勘定科目は使用中です: {code}"))
            }
            StoreError::AssetPosted(id) => {
                Self::Conflict(format!("固定資産に記帳済みの償却費があります: {id}"))
            }
            StoreError::AssetInUse(id) => Self::Conflict(format!("固定資産は使用中です: {id}")),
            StoreError::DepreciationConflict {
                asset_id,
                fiscal_year,
            } => Self::Conflict(format!(
                "減価償却費が競合しています: asset_id={asset_id}, fiscal_year={fiscal_year}"
            )),
            StoreError::DuplicateContentHash(hash) => {
                Self::Conflict(format!("同じ content_hash の仕訳が既に存在します: {hash}"))
            }
            StoreError::ImportAlreadyImported(file) => {
                Self::Conflict(format!("このファイルは既に取り込まれています: {file}"))
            }
            StoreError::ImportHasInvalidRows(rows) => Self::Validation {
                message: format!("取り込めない行が {} 行あります", rows.len()),
                details: Some(serde_json::to_value(&rows).unwrap_or(Value::Null)),
            },
            StoreError::Imports(error) => Self::Validation {
                message: error.to_string(),
                details: None,
            },
            StoreError::Ledger(error) => Self::from(error),
            StoreError::Tax(error) => Self::from(error),
            other => store_error_domain(other),
        }
    }
}

fn store_error_domain(value: StoreError) -> ApiError {
    match value {
        StoreError::Securities(error) => ApiError::from(error),
        StoreError::SecuritiesAccountNotFound(id) => {
            ApiError::NotFound(format!("証券口座が見つかりません: {id}"))
        }
        StoreError::SecuritiesInstrumentNotFound(id) => {
            ApiError::NotFound(format!("銘柄が見つかりません: {id}"))
        }
        StoreError::SecuritiesTransactionNotFound(id) => {
            ApiError::NotFound(format!("証券取引が見つかりません: {id}"))
        }
        StoreError::SecuritiesIncomeNotFound(id) => {
            ApiError::NotFound(format!("証券収益が見つかりません: {id}"))
        }
        StoreError::SecuritiesRsuVestNotFound(id) => {
            ApiError::NotFound(format!("RSU 受給が見つかりません: {id}"))
        }
        StoreError::SecuritiesCarryoverNotFound(year) => {
            ApiError::NotFound(format!("繰越損失の残高が見つかりません: {year}"))
        }
        StoreError::ForeignTaxCarryoverNotFound(year) => {
            ApiError::NotFound(format!("外国税額控除の繰越残高が見つかりません: {year}"))
        }
        StoreError::SecuritiesAccountAlreadyExists(key) => {
            ApiError::Conflict(format!("証券口座は既に存在します: {key}"))
        }
        StoreError::SecuritiesAccountInUse(id) => {
            ApiError::Conflict(format!("証券口座は使用中です: {id}"))
        }
        StoreError::SecuritiesInstrumentAlreadyExists(key) => {
            ApiError::Conflict(format!("銘柄は既に存在します: {key}"))
        }
        StoreError::SecuritiesInstrumentInUse(id) => {
            ApiError::Conflict(format!("銘柄は使用中です: {id}"))
        }
        StoreError::Fx(error) => ApiError::from(error),
        StoreError::RateConflict {
            rate_date,
            kind,
            source_id,
        } => ApiError::Conflict(format!(
            "為替レートが競合しています: {rate_date} ({kind}, {source_id})"
        )),
        StoreError::BackupDestinationExists(path) => ApiError::Conflict(format!(
            "バックアップ先に既にファイルがあります: {}",
            path.display()
        )),
        StoreError::InvalidPath(path) => {
            ApiError::BadRequest(format!("パスが不正です: {}", path.display()))
        }
        StoreError::UnknownTable(table) => {
            ApiError::BadRequest(format!("テーブルが見つかりません: {table}"))
        }
        StoreError::InvalidTableName(table) => {
            ApiError::BadRequest(format!("テーブル名が不正です: {table}"))
        }
        StoreError::UnsupportedValue {
            table,
            column,
            kind,
        } => ApiError::Validation {
            message: format!("エクスポートできない値種別です: {table}.{column} ({kind})"),
            details: None,
        },
        _ => ApiError::Internal,
    }
}
