//! FUN COMMENTS R1 — comentarios con respuestas (1 nivel), paginación por
//! cursor y borrado lógico de comentarios propios.

use crate::auth::{self, AuthUser};
use crate::error::{FunError, FunResult};
use crate::proto::*;
use crate::routes::{decode, encode, query_param};
use crate::state::AppState;
use crate::validation::{clean_text, make_cursor, parse_cursor, parse_uuid};
use axum::body::Bytes;
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, sqlx::FromRow)]
struct CommentRow {
    id: Uuid,
    post_id: Uuid,
    parent_id: Option<Uuid>,
    author_id: Uuid,
    author_name: String,
    content: String,
    created_micro: i64,
    deleted: bool,
}

impl CommentRow {
    fn to_proto(&self) -> Comment {
        Comment {
            id: self.id.to_string(),
            post_id: self.post_id.to_string(),
            parent_id: self.parent_id.map(|p| p.to_string()).unwrap_or_default(),
            author_id: self.author_id.to_string(),
            author_name: self.author_name.clone(),
            content: if self.deleted {
                String::new()
            } else {
                self.content.clone()
            },
            created_at_unix: self.created_micro.div_euclid(1_000_000),
            deleted: self.deleted,
        }
    }
}

const COMMENT_COLUMNS: &str = "\
    c.id, c.post_id, c.parent_id, c.author_id, u.display_name AS author_name, \
    CASE WHEN c.deleted_at IS NULL THEN c.content ELSE '' END AS content, \
    (EXTRACT(EPOCH FROM c.created_at) * 1000000)::bigint AS created_micro, \
    (c.deleted_at IS NOT NULL) AS deleted";

const COMMENT_FROM: &str = "FROM comments c JOIN users u ON u.id = c.author_id";

const BLOCK_FILTER: &str =
    "AND c.author_id NOT IN (SELECT blocked_id FROM user_blocks WHERE blocker_id = $2)";

/// GET /v1/posts/:id/comments — comentarios en orden cronológico.
pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(post_id): Path<String>,
    Query(params): Query<HashMap<String, String>>,
) -> FunResult<Response> {
    let user = auth::authenticate(&state, &headers).await?;
    let pid = parse_uuid(&post_id)?;

    let alive: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM posts WHERE id = $1 AND deleted_at IS NULL")
            .bind(pid)
            .fetch_optional(&state.0.pool)
            .await?;
    if alive.is_none() {
        return Err(FunError::NotFound);
    }

    let limit: i64 = query_param(&params, "limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(50)
        .clamp(1, 100);
    let cursor = match query_param(&params, "cursor") {
        Some(c) => Some(parse_cursor(&c)?),
        None => None,
    };

    let rows: Vec<CommentRow> = match cursor {
        Some((micro, id)) => {
            let ts = time::OffsetDateTime::from_unix_timestamp_nanos((micro * 1000) as i128)
                .map_err(|_| FunError::BadRequest("cursor no válido".to_string()))?;
            sqlx::query_as::<_, CommentRow>(&format!(
                "SELECT {COMMENT_COLUMNS} {COMMENT_FROM} \
                 WHERE c.post_id = $1 {BLOCK_FILTER} AND (c.created_at, c.id) > ($3, $4) \
                 ORDER BY c.created_at ASC, c.id ASC LIMIT $5"
            ))
            .bind(pid)
            .bind(user.id)
            .bind(ts)
            .bind(id)
            .bind(limit)
            .fetch_all(&state.0.pool)
            .await?
        }
        None => {
            sqlx::query_as::<_, CommentRow>(&format!(
                "SELECT {COMMENT_COLUMNS} {COMMENT_FROM} \
                 WHERE c.post_id = $1 {BLOCK_FILTER} \
                 ORDER BY c.created_at ASC, c.id ASC LIMIT $3"
            ))
            .bind(pid)
            .bind(user.id)
            .bind(limit)
            .fetch_all(&state.0.pool)
            .await?
        }
    };

    let has_more = rows.len() as i64 == limit;
    let next_cursor = rows
        .last()
        .map(|r| make_cursor(r.created_micro, r.id))
        .unwrap_or_default();

    Ok(encode(&ListCommentsResponse {
        comments: rows.iter().map(CommentRow::to_proto).collect(),
        next_cursor,
        has_more,
    }))
}

/// POST /v1/posts/:id/comments — crea un comentario o una respuesta.
pub async fn create(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Path(post_id): Path<String>,
    body: Bytes,
) -> FunResult<Response> {
    // Interruptor de emergencia: durante un ataque se pausa comentar.
    if state.0.kill.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(FunError::Maintenance);
    }
    let user: AuthUser = auth::authenticate(&state, &headers).await?;
    // ¿Está cumpliendo un enfriamiento por abuso previo?
    crate::abuse::gate(&state, user.id)?;

    // Última IP conocida del autor: se actualiza en CADA intento de
    // comentario (igual que al publicar), para el ban en cascada y el panel.
    let ip = crate::ipguard::client_ip(&headers, peer);
    sqlx::query("UPDATE users SET last_ip = $1 WHERE id = $2")
        .bind(ip.to_string())
        .bind(user.id)
        .execute(&state.0.pool)
        .await?;

    // Ráfaga: un comentario cada N segundos por identidad.
    let burst = state.0.cfg.comment_burst_seconds;
    if burst > 0
        && !state.0.limiter.check(
            &format!("commentburst:{}", user.id),
            1,
            Duration::from_secs(burst),
        )
    {
        // Reintentar el abuso no es gratis: castigo progresivo.
        return Err(crate::abuse::penalize(&state, user.id, "comentar").await);
    }

    let per_hour = state.0.cfg.comment_limit_per_hour;
    if !state.0.limiter.check(
        &format!("comment:{}", user.id),
        per_hour,
        Duration::from_secs(3600),
    ) {
        return Err(crate::abuse::penalize(&state, user.id, "comentar").await);
    }

    let req = decode::<CreateCommentRequest>(body).await?;
    let path_pid = parse_uuid(&post_id)?;
    let pid = parse_uuid(&req.post_id)?;
    if pid != path_pid {
        return Err(FunError::BadRequest(
            "post_id no coincide con la ruta".to_string(),
        ));
    }
    let content = clean_text(&req.content, state.0.cfg.comment_max_chars)?;

    // Filtro de palabras del panel: error interno GENÉRICO (anti-evasión).
    if state.0.words.is_blocked(&content) {
        return Err(FunError::Internal);
    }

    let parent: Option<Uuid> = if req.parent_id.trim().is_empty() {
        None
    } else {
        Some(parse_uuid(&req.parent_id)?)
    };

    // El post debe existir y estar vivo.
    let alive: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM posts WHERE id = $1 AND deleted_at IS NULL")
            .bind(pid)
            .fetch_optional(&state.0.pool)
            .await?;
    if alive.is_none() {
        return Err(FunError::NotFound);
    }

    // Respuestas: el comentario padre debe existir, ser del mismo post, estar
    // vivo y ser raíz (profundidad máxima 1).
    if let Some(parent_id) = parent {
        let parent_row: Option<Option<Uuid>> = sqlx::query_scalar(
            "SELECT parent_id FROM comments WHERE id = $1 AND post_id = $2 AND deleted_at IS NULL",
        )
        .bind(parent_id)
        .bind(pid)
        .fetch_optional(&state.0.pool)
        .await?;
        match parent_row {
            None => return Err(FunError::NotFound),
            Some(Some(_)) => {
                return Err(FunError::BadRequest(
                    "solo se puede responder a comentarios raíz".to_string(),
                ))
            }
            Some(None) => {}
        }
    }

    let idem = req.idempotency_key.trim().to_string();
    if idem.len() > 128 {
        return Err(FunError::BadRequest(
            "clave de idempotencia demasiado larga".to_string(),
        ));
    }

    let mut tx = state.0.pool.begin().await?;

    if !idem.is_empty() {
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT resource_id FROM idempotency_keys \
             WHERE user_id = $1 AND endpoint = 'comments' AND idem_key = $2",
        )
        .bind(user.id)
        .bind(&idem)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(cid) = existing {
            tx.rollback().await?;
            let row = fetch_comment_row(&state, cid)
                .await?
                .ok_or(FunError::NotFound)?;
            return Ok(encode(&row.to_proto()));
        }
    }

    // Anti-duplicado: el mismo texto pegado muchas veces se rechaza. Va
    // DESPUÉS de la idempotencia: un reintento de red (misma clave) no es spam.
    if state
        .0
        .dupes
        .seen(user.id, &content, state.0.cfg.duplicate_window_seconds)
    {
        tx.rollback().await?;
        return Err(FunError::Conflict(
            "ya escribiste exactamente ese comentario hace muy poco".to_string(),
        ));
    }

    let inserted: Uuid = sqlx::query_scalar(
        "INSERT INTO comments (post_id, parent_id, author_id, content) \
         VALUES ($1, $2, $3, $4) RETURNING id",
    )
    .bind(pid)
    .bind(parent)
    .bind(user.id)
    .bind(&content)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query("UPDATE posts SET comment_count = comment_count + 1 WHERE id = $1")
        .bind(pid)
        .execute(&mut *tx)
        .await?;

    if !idem.is_empty() {
        let res = sqlx::query(
            "INSERT INTO idempotency_keys (user_id, idem_key, endpoint, resource_id) \
             VALUES ($1, $2, 'comments', $3)",
        )
        .bind(user.id)
        .bind(&idem)
        .bind(inserted)
        .execute(&mut *tx)
        .await;
        if let Err(e) = res {
            if crate::error::is_unique_violation(&e) {
                tx.rollback().await?;
                let cid: Uuid = sqlx::query_scalar(
                    "SELECT resource_id FROM idempotency_keys \
                     WHERE user_id = $1 AND endpoint = 'comments' AND idem_key = $2",
                )
                .bind(user.id)
                .bind(&idem)
                .fetch_one(&state.0.pool)
                .await?;
                let row = fetch_comment_row(&state, cid)
                    .await?
                    .ok_or(FunError::NotFound)?;
                return Ok(encode(&row.to_proto()));
            }
            return Err(e.into());
        }
    }

    tx.commit().await?;
    let row = fetch_comment_row(&state, inserted)
        .await?
        .ok_or(FunError::Internal)?;
    Ok(encode(&row.to_proto()))
}

/// DELETE /v1/comments/:id — elimina un comentario propio (borrado lógico).
pub async fn delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(comment_id): Path<String>,
) -> FunResult<Response> {
    let user = auth::authenticate(&state, &headers).await?;
    let cid = parse_uuid(&comment_id)?;

    let mut tx = state.0.pool.begin().await?;

    let res = sqlx::query(
        "UPDATE comments SET deleted_at = now() \
         WHERE id = $1 AND author_id = $2 AND deleted_at IS NULL",
    )
    .bind(cid)
    .bind(user.id)
    .execute(&mut *tx)
    .await?;

    if res.rows_affected() == 0 {
        let alive: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM comments WHERE id = $1 AND deleted_at IS NULL")
                .bind(cid)
                .fetch_optional(&state.0.pool)
                .await?;
        return Err(if alive.is_some() {
            FunError::Forbidden("solo el autor puede eliminar su comentario".to_string())
        } else {
            FunError::NotFound
        });
    }

    sqlx::query(
        "UPDATE posts SET comment_count = GREATEST(comment_count - 1, 0) \
         WHERE id = (SELECT post_id FROM comments WHERE id = $1)",
    )
    .bind(cid)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(encode(&Empty {}))
}

async fn fetch_comment_row(state: &AppState, cid: Uuid) -> FunResult<Option<CommentRow>> {
    sqlx::query_as::<_, CommentRow>(&format!(
        "SELECT {COMMENT_COLUMNS} {COMMENT_FROM} WHERE c.id = $1"
    ))
    .bind(cid)
    .fetch_optional(&state.0.pool)
    .await
    .map_err(Into::into)
}
