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

    /// 429 con cabecera Retry-After (segundos que el cliente debe esperar).
    #[error("{0}")]
    RateLimited(String, u64),

    /// 400: falta o no es válida la prueba de trabajo (PoW).
    #[error("{0}")]
    Challenge(String),

    /// 503: el interruptor de emergencia pausó la operación.
    #[error("servicio pausado temporalmente")]
    Maintenance,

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
        // RateLimited lleva la cabecera Retry-After: se construye aparte.
        if let FunError::RateLimited(message, secs) = &self {
            let mut headers = axum::http::HeaderMap::new();
            let value = axum::http::HeaderValue::from_str(&secs.max(1).to_string())
                .unwrap_or_else(|_| axum::http::HeaderValue::from_static("60"));
            headers.insert(axum::http::header::RETRY_AFTER, value);
            return (
                StatusCode::TOO_MANY_REQUESTS,
                headers,
                Json(ErrorBody {
                    code: "rate_limited",
                    message: message.clone(),
                }),
            )
                .into_response();
        }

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
            // RateLimited se maneja arriba (con Retry-After); este brazo solo
            // satisface la exhaustividad del match.
            FunError::RateLimited(m, _) => {
                (StatusCode::TOO_MANY_REQUESTS, "rate_limited", m.clone())
            }
            FunError::Challenge(m) => (StatusCode::BAD_REQUEST, "pow_required", m.clone()),
            FunError::Maintenance => (
                StatusCode::SERVICE_UNAVAILABLE,
                "maintenance",
                "las publicaciones están pausadas temporalmente; inténtalo en un rato"
                    .to_string(),
            ),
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
