//! FUN GUARD R1 — reportes y bloqueos gestionados por usuarios.

use crate::auth::{self, AuthUser};
use crate::error::{FunError, FunResult};
use crate::proto::*;
use crate::routes::{decode, encode};
use crate::state::AppState;
use crate::validation::parse_uuid;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use std::time::Duration;
use uuid::Uuid;

/// POST /v1/reports — reporta una publicación o un comentario.
pub async fn report(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    let user: AuthUser = auth::authenticate(&state, &headers).await?;

    if !state.0.limiter.check(
        &format!("report:{}", user.id),
        10,
        Duration::from_secs(3600),
    ) {
        return Err(FunError::TooManyRequests(
            "demasiados reportes; espera un rato".to_string(),
        ));
    }

    let req = decode::<ReportRequest>(body).await?;
    if req.reason < 1 || req.reason > 5 {
        return Err(FunError::BadRequest(
            "motivo de reporte no válido".to_string(),
        ));
    }
    let target_id = parse_uuid(&req.target_id)?;

    match req.target_type() {
        TargetType::Post => {
            let alive: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM posts WHERE id = $1 AND deleted_at IS NULL")
                    .bind(target_id)
                    .fetch_optional(&state.0.pool)
                    .await?;
            if alive.is_none() {
                return Err(FunError::NotFound);
            }
            insert_report(&state, user.id, "post", Some(target_id), None, req.reason).await?;
        }
        TargetType::Comment => {
            let alive: Option<Uuid> =
                sqlx::query_scalar("SELECT id FROM comments WHERE id = $1 AND deleted_at IS NULL")
                    .bind(target_id)
                    .fetch_optional(&state.0.pool)
                    .await?;
            if alive.is_none() {
                return Err(FunError::NotFound);
            }
            insert_report(
                &state,
                user.id,
                "comment",
                None,
                Some(target_id),
                req.reason,
            )
            .await?;
        }
        _ => {
            return Err(FunError::BadRequest(
                "tipo de objetivo no válido".to_string(),
            ))
        }
    }

    // Duplicado del mismo usuario → se considera éxito (idempotente).
    Ok(encode(&Empty {}))
}

async fn insert_report(
    state: &AppState,
    reporter: Uuid,
    target_type: &str,
    post_id: Option<Uuid>,
    comment_id: Option<Uuid>,
    reason: i32,
) -> FunResult<()> {
    let res = sqlx::query(
        "INSERT INTO reports (reporter_id, target_type, post_id, comment_id, reason) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(reporter)
    .bind(target_type)
    .bind(post_id)
    .bind(comment_id)
    .bind(reason as i16)
    .execute(&state.0.pool)
    .await;

    match res {
        Ok(_) => Ok(()),
        Err(e) if crate::error::is_unique_violation(&e) => Ok(()), // ya reportado
        Err(e) => Err(e.into()),
    }
}

/// POST /v1/blocks — bloquea a otra identidad (su contenido desaparece del feed).
pub async fn block(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    let user: AuthUser = auth::authenticate(&state, &headers).await?;

    // Límite anti-abuso (bloquear es barato: sin cupo, martillea la BD).
    if !state
        .0
        .limiter
        .check(&format!("block:{}", user.id), 60, Duration::from_secs(3600))
    {
        return Err(FunError::TooManyRequests(
            "demasiados bloqueos seguidos; espera un rato".to_string(),
        ));
    }

    let req = decode::<BlockRequest>(body).await?;
    let target = parse_uuid(&req.user_id)?;
    if target == user.id {
        return Err(FunError::BadRequest(
            "no puedes bloquearte a ti mismo".to_string(),
        ));
    }

    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE id = $1 AND status = 'active'")
            .bind(target)
            .fetch_optional(&state.0.pool)
            .await?;
    if exists.is_none() {
        return Err(FunError::NotFound);
    }

    sqlx::query(
        "INSERT INTO user_blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(user.id)
    .bind(target)
    .execute(&state.0.pool)
    .await?;

    Ok(encode(&Empty {}))
}

/// DELETE /v1/blocks/:id — desbloquea.
pub async fn unblock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> FunResult<Response> {
    let user: AuthUser = auth::authenticate(&state, &headers).await?;
    let target = parse_uuid(&id)?;

    let res = sqlx::query("DELETE FROM user_blocks WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(user.id)
        .bind(target)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    Ok(encode(&Empty {}))
}

/// GET /v1/blocks — lista de identidades bloqueadas.
pub async fn list_blocks(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Response> {
    let user: AuthUser = auth::authenticate(&state, &headers).await?;

    let rows: Vec<(Uuid, String, bool, time::OffsetDateTime)> = sqlx::query_as(
        "SELECT u.id, u.display_name, u.is_custom_name, u.created_at \
         FROM user_blocks b JOIN users u ON u.id = b.blocked_id \
         WHERE b.blocker_id = $1 ORDER BY b.created_at DESC",
    )
    .bind(user.id)
    .fetch_all(&state.0.pool)
    .await?;

    Ok(encode(&ListBlocksResponse {
        users: rows
            .into_iter()
            .map(|r| User {
                id: r.0.to_string(),
                display_name: r.1,
                is_custom_name: r.2,
                created_at_unix: r.3.unix_timestamp(),
            })
            .collect(),
    }))
}
