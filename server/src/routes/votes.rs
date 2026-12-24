//! FUN VOTE R1 — sistema de votación.
//!
//! Garantías:
//! - Un único voto activo por identidad y publicación: PK (post_id, user_id)
//!   en PostgreSQL + operación transaccional con bloqueo de fila.
//! - El cliente nunca envía contadores: los totales los calcula el servidor.
//! - Cambiar de voto y retirar el voto son operaciones atómicas.

use crate::auth::{self, AuthUser};
use crate::error::{FunError, FunResult};
use crate::proto::*;
use crate::routes::{decode, encode};
use crate::state::AppState;
use crate::validation::parse_uuid;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use std::time::Duration;
use uuid::Uuid;

/// POST /v1/votes — vota (+1 / -1), cambia de voto o retira el voto (0).
pub async fn vote(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    let user: AuthUser = auth::authenticate(&state, &headers).await?;
    // ¿Está cumpliendo un enfriamiento por abuso previo?
    crate::abuse::gate(&state, user.id)?;

    let per_minute = state.0.cfg.vote_limit_per_minute;
    if !state.0.limiter.check(
        &format!("vote:{}", user.id),
        per_minute,
        Duration::from_secs(60),
    ) {
        // Martillear votos también alimenta el castigo progresivo.
        return Err(crate::abuse::penalize(&state, user.id, "votar").await);
    }

    let req = decode::<VoteRequest>(body).await?;
    if !(req.value == -1 || req.value == 0 || req.value == 1) {
        return Err(FunError::BadRequest("valor de voto no válido".to_string()));
    }
    let pid = parse_uuid(&req.post_id)?;

    let mut tx = state.0.pool.begin().await?;

    // Bloquea la fila del post: evita carreras en los contadores.
    let post: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM posts WHERE id = $1 AND deleted_at IS NULL FOR UPDATE")
            .bind(pid)
            .fetch_optional(&mut *tx)
            .await?;
    let post = post.ok_or(FunError::NotFound)?;

    // No se puede interactuar con autores bloqueados.
    let blocked: Option<i32> = sqlx::query_scalar(
        "SELECT 1 FROM user_blocks WHERE blocker_id = $1 \
         AND blocked_id = (SELECT author_id FROM posts WHERE id = $2)",
    )
    .bind(user.id)
    .bind(pid)
    .fetch_optional(&mut *tx)
    .await?;
    if blocked.is_some() {
        tx.rollback().await?;
        return Err(FunError::Forbidden(
            "has bloqueado a este autor".to_string(),
        ));
    }

    // Mutación del voto: INSERT/UPDATE con PK compuesta impide duplicados.
    if req.value == 0 {
        sqlx::query("DELETE FROM votes WHERE post_id = $1 AND user_id = $2")
            .bind(pid)
            .bind(user.id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query(
            "INSERT INTO votes (post_id, user_id, value) VALUES ($1, $2, $3) \
             ON CONFLICT (post_id, user_id) \
             DO UPDATE SET value = EXCLUDED.value, updated_at = now() \
             WHERE votes.value <> EXCLUDED.value",
        )
        .bind(pid)
        .bind(user.id)
        .bind(req.value as i16)
        .execute(&mut *tx)
        .await?;
    }

    // Los contadores reales siempre los recalcula el servidor.
    sqlx::query(
        "UPDATE posts SET \
           upvotes = (SELECT COUNT(*) FROM votes WHERE post_id = $1 AND value = 1), \
           downvotes = (SELECT COUNT(*) FROM votes WHERE post_id = $1 AND value = -1) \
         WHERE id = $1",
    )
    .bind(pid)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let row = crate::routes::posts::fetch_post_row(&state, post, user.id)
        .await?
        .ok_or(FunError::Internal)?;
    Ok(encode(&row.to_proto()))
}
