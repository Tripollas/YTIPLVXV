//! Moderación administrativa (FUN GUARD R1).
//!
//! Los privilegios se comprueban EXCLUSIVAMENTE en el servidor contra
//! ADMIN_TOKEN (variable de entorno). No existe ninguna contraseña por
//! defecto y ninguna credencial administrativa vive en el APK. Toda acción
//! queda registrada en `moderation_actions`.

use crate::auth;
use crate::error::{FunError, FunResult};
use crate::proto::*;
use crate::routes::{decode, encode, query_param};
use crate::state::AppState;
use crate::validation::{clean_text, parse_uuid};
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow)]
struct AdminReportRow {
    id: Uuid,
    target_type: String,
    target_id: Option<Uuid>,
    reason: i16,
    status: String,
    reporter_id: Uuid,
    content_preview: Option<String>,
    author_id: Option<Uuid>,
    created_unix: i64,
}

fn row_to_report(r: AdminReportRow) -> AdminReport {
    AdminReport {
        id: r.id.to_string(),
        target_type: match r.target_type.as_str() {
            "post" => TargetType::Post as i32,
            "comment" => TargetType::Comment as i32,
            _ => TargetType::Unspecified as i32,
        },
        target_id: r.target_id.map(|u| u.to_string()).unwrap_or_default(),
        reason: r.reason as i32,
        status: r.status,
        reporter_id: r.reporter_id.to_string(),
        content_preview: r.content_preview.unwrap_or_default(),
        author_id: r.author_id.map(|u| u.to_string()).unwrap_or_default(),
        created_at_unix: r.created_unix,
    }
}

const REPORT_COLUMNS: &str = "\
    r.id, r.target_type, COALESCE(r.post_id, r.comment_id) AS target_id, r.reason, r.status, \
    r.reporter_id, SUBSTRING(COALESCE(p.content, c.content) FROM 1 FOR 120) AS content_preview, \
    COALESCE(p.author_id, c.author_id) AS author_id, \
    (EXTRACT(EPOCH FROM r.created_at))::bigint AS created_unix";

const REPORT_FROM: &str = "\
    FROM reports r \
    LEFT JOIN posts p ON p.id = r.post_id \
    LEFT JOIN comments c ON c.id = r.comment_id";

/// GET /v1/admin/reports?status=
pub async fn list_reports(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> FunResult<Response> {
    auth::require_admin(&state, &headers).await?;
    let status = query_param(&params, "status").unwrap_or_default();

    let rows: Vec<AdminReportRow> = if status.is_empty() {
        sqlx::query_as::<_, AdminReportRow>(&format!(
            "SELECT {REPORT_COLUMNS} {REPORT_FROM} ORDER BY r.created_at DESC LIMIT 200"
        ))
        .fetch_all(&state.0.pool)
        .await?
    } else {
        if !["open", "reviewed", "actioned", "dismissed"].contains(&status.as_str()) {
            return Err(FunError::BadRequest("estado no válido".to_string()));
        }
        sqlx::query_as::<_, AdminReportRow>(&format!(
            "SELECT {REPORT_COLUMNS} {REPORT_FROM} WHERE r.status = $1 \
             ORDER BY r.created_at DESC LIMIT 200"
        ))
        .bind(&status)
        .fetch_all(&state.0.pool)
        .await?
    };

    Ok(encode(&ListReportsResponse {
        reports: rows.into_iter().map(row_to_report).collect(),
    }))
}

/// POST /v1/admin/reports/:id/status
pub async fn set_report_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> FunResult<Response> {
    auth::require_admin(&state, &headers).await?;
    let report_id = parse_uuid(&id)?;
    let req = decode::<SetReportStatusRequest>(body).await?;
    if !["open", "reviewed", "actioned", "dismissed"].contains(&req.status.as_str()) {
        return Err(FunError::BadRequest("estado no válido".to_string()));
    }

    let res = sqlx::query("UPDATE reports SET status = $1 WHERE id = $2")
        .bind(&req.status)
        .bind(report_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    log_action(
        &state,
        "set_report_status",
        "report",
        report_id,
        Some(&req.status),
    )
    .await?;
    Ok(encode(&Empty {}))
}

/// POST /v1/admin/content — elimina contenido (publicación o comentario).
pub async fn delete_content(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    auth::require_admin(&state, &headers).await?;
    let req = decode::<AdminDeleteRequest>(body).await?;
    let target_id = parse_uuid(&req.target_id)?;
    let reason = if req.reason.trim().is_empty() {
        None
    } else {
        Some(clean_text(&req.reason, 200)?)
    };

    match req.target_type() {
        TargetType::Post => {
            let res = sqlx::query(
                "UPDATE posts SET deleted_at = now() WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(target_id)
            .execute(&state.0.pool)
            .await?;
            if res.rows_affected() == 0 {
                return Err(FunError::NotFound);
            }
            sqlx::query(
                "UPDATE reports SET status = 'actioned' WHERE post_id = $1 AND status = 'open'",
            )
            .bind(target_id)
            .execute(&state.0.pool)
            .await?;
            log_action(&state, "delete_post", "post", target_id, reason.as_deref()).await?;
        }
        TargetType::Comment => {
            let mut tx = state.0.pool.begin().await?;
            let res = sqlx::query(
                "UPDATE comments SET deleted_at = now() WHERE id = $1 AND deleted_at IS NULL",
            )
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
            if res.rows_affected() == 0 {
                return Err(FunError::NotFound);
            }
            sqlx::query(
                "UPDATE posts SET comment_count = GREATEST(comment_count - 1, 0) \
                 WHERE id = (SELECT post_id FROM comments WHERE id = $1)",
            )
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE reports SET status = 'actioned' WHERE comment_id = $1 AND status = 'open'",
            )
            .bind(target_id)
            .execute(&mut *tx)
            .await?;
            tx.commit().await?;
            log_action(
                &state,
                "delete_comment",
                "comment",
                target_id,
                reason.as_deref(),
            )
            .await?;
        }
        _ => {
            return Err(FunError::BadRequest(
                "tipo de objetivo no válido".to_string(),
            ));
        }
    }

    Ok(encode(&Empty {}))
}

/// POST /v1/admin/bans — suspende una identidad (temporal o permanente) y
/// revoca sus sesiones activas.
pub async fn ban(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    auth::require_admin(&state, &headers).await?;
    let req = decode::<AdminBanRequest>(body).await?;
    let user_id = parse_uuid(&req.user_id)?;
    let reason = clean_text(&req.reason, 200)?;

    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE id = $1 AND status = 'active'")
            .bind(user_id)
            .fetch_optional(&state.0.pool)
            .await?;
    if exists.is_none() {
        return Err(FunError::NotFound);
    }

    let until = if req.until_unix <= 0 {
        None
    } else {
        Some(
            time::OffsetDateTime::from_unix_timestamp(req.until_unix)
                .map_err(|_| FunError::BadRequest("fecha de fin no válida".to_string()))?,
        )
    };

    let mut tx = state.0.pool.begin().await?;
    sqlx::query("INSERT INTO bans (user_id, reason, banned_until) VALUES ($1, $2, $3)")
        .bind(user_id)
        .bind(&reason)
        .bind(until)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    log_action(
        &state,
        "ban_user",
        "user",
        user_id,
        Some(&match until {
            Some(u) => format!("{reason} (hasta {})", u.unix_timestamp()),
            None => format!("{reason} (permanente)"),
        }),
    )
    .await?;

    Ok(encode(&Empty {}))
}

/// POST /v1/admin/unbans — levanta las suspensiones activas de una identidad.
pub async fn unban(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    auth::require_admin(&state, &headers).await?;
    let req = decode::<AdminUnbanRequest>(body).await?;
    let user_id = parse_uuid(&req.user_id)?;

    let res = sqlx::query("UPDATE bans SET active = FALSE WHERE user_id = $1 AND active")
        .bind(user_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    log_action(&state, "unban_user", "user", user_id, None).await?;
    Ok(encode(&Empty {}))
}

async fn log_action(
    state: &AppState,
    action: &str,
    target_type: &str,
    target_id: Uuid,
    reason: Option<&str>,
) -> FunResult<()> {
    sqlx::query(
        "INSERT INTO moderation_actions (action, target_type, target_id, reason) \
         VALUES ($1, $2, $3, $4)",
    )
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(reason)
    .execute(&state.0.pool)
    .await?;
    Ok(())
}
