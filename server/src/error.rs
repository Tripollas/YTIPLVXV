//! Errores del servidor. Se exponen como JSON `{"code", "message"}` con el
//! código HTTP apropiado. Los errores internos nunca filtran detalles.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use time::format_description::well_known::Rfc2822;
use time::OffsetDateTime;

#[derive(Debug, thiserror::Error)]
pub enum FunError {
    #[error("error de base de datos")]
    Db(#[from] sqlx::Error),

    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("recurso no encontrado")]
    NotFound,

    #[error("{0}")]
    Conflict(String),

    #[error("{0}")]
    TooManyRequests(String),

    #[error("identidad suspendida: {reason}")]
    Banned {
        reason: String,
        until: Option<OffsetDateTime>,
    },

    #[error("error interno")]
    Internal,
}

pub type FunResult<T> = Result<T, FunError>;

#[derive(Serialize)]
struct ErrorBody {
    code: &'static str,
    message: String,
}

impl IntoResponse for FunError {
    fn into_response(self) -> Response {
        let (status, code, message) = match &self {
            FunError::Db(e) => {
                tracing::error!(error = ?e, "error de base de datos");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "error interno".to_string(),
                )
            }
            FunError::BadRequest(m) => (StatusCode::BAD_REQUEST, "bad_request", m.clone()),
            FunError::Unauthorized(m) => (StatusCode::UNAUTHORIZED, "unauthorized", m.clone()),
            FunError::Forbidden(m) => (StatusCode::FORBIDDEN, "forbidden", m.clone()),
            FunError::NotFound => (StatusCode::NOT_FOUND, "not_found", "no existe".to_string()),
            FunError::Conflict(m) => (StatusCode::CONFLICT, "conflict", m.clone()),
            FunError::TooManyRequests(m) => {
                (StatusCode::TOO_MANY_REQUESTS, "rate_limited", m.clone())
            }
            FunError::Banned { reason, until } => (
                StatusCode::FORBIDDEN,
                "banned",
                match until {
                    Some(u) => format!(
                        "tu identidad está suspendida ({reason}) hasta {}",
                        u.format(&Rfc2822).unwrap_or_default()
                    ),
                    None => format!("tu identidad está suspendida permanentemente ({reason})"),
                },
            ),
            FunError::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "error interno".to_string(),
            ),
        };

        (status, Json(ErrorBody { code, message })).into_response()
    }
}

/// Detecta violación de unicidad de PostgreSQL (23505).
pub fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505")
    )
}
