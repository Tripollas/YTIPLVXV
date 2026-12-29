//! FUNACIÓN R1 — publicaciones: crear, editar, eliminar y feed cronológico
//! con paginación por cursor. El servidor es la única autoridad de los datos.

use crate::auth;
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

/// Columnas del feed (JOIN con usuario y voto del espectador).
const POST_COLUMNS: &str = "\
    p.id, p.author_id, u.display_name AS author_name, p.content, \
    (EXTRACT(EPOCH FROM p.created_at) * 1000000)::bigint AS created_micro, \
    COALESCE((EXTRACT(EPOCH FROM p.edited_at) * 1000000)::bigint, 0) AS edited_micro, \
    p.upvotes, p.downvotes, p.comment_count, COALESCE(v.value, 0)::int AS my_vote";

const POST_FROM: &str = "\
    FROM posts p \
    JOIN users u ON u.id = p.author_id \
    LEFT JOIN votes v ON v.post_id = p.id AND v.user_id = ";

const FEED_FILTER: &str = "\
    WHERE p.deleted_at IS NULL \
      AND p.author_id NOT IN (SELECT blocked_id FROM user_blocks WHERE blocker_id = $1) \
      AND NOT EXISTS (SELECT 1 FROM bans b WHERE b.user_id = p.author_id \
                      AND b.active AND (b.banned_until IS NULL OR b.banned_until > now()))";

#[derive(Debug, sqlx::FromRow)]
pub struct PostRow {
    pub id: Uuid,
    pub author_id: Uuid,
    pub author_name: String,
    pub content: String,
    pub created_micro: i64,
    pub edited_micro: i64,
    pub upvotes: i32,
    pub downvotes: i32,
    pub comment_count: i32,
    pub my_vote: i32,
}

impl PostRow {
    pub fn to_proto(&self) -> Post {
        Post {
            id: self.id.to_string(),
            author_id: self.author_id.to_string(),
            author_name: self.author_name.clone(),
            content: self.content.clone(),
            created_at_unix: self.created_micro.div_euclid(1_000_000),
            edited_at_unix: self.edited_micro.div_euclid(1_000_000),
            upvotes: self.upvotes,
            downvotes: self.downvotes,
            comment_count: self.comment_count,
            my_vote: self.my_vote,
        }
    }
}

/// GET /v1/posts — feed cronológico (el más nuevo primero) con cursor.
pub async fn list(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> FunResult<Response> {
    let user = auth::authenticate(&state, &headers).await?;

    let limit: i64 = query_param(&params, "limit")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(20)
        .clamp(1, 50);
    let cursor = match query_param(&params, "cursor") {
        Some(c) => Some(parse_cursor(&c)?),
        None => None,
    };
    // Los anuncios oficiales solo viajan en la primera página.
    let first_page = cursor.is_none();

    let rows: Vec<PostRow> = match cursor {
        Some((micro, id)) => {
            let ts = time::OffsetDateTime::from_unix_timestamp_nanos((micro * 1000) as i128)
                .map_err(|_| FunError::BadRequest("cursor no válido".to_string()))?;
            sqlx::query_as::<_, PostRow>(&format!(
                "SELECT {POST_COLUMNS} {POST_FROM}$1 {FEED_FILTER} \
                 AND (p.created_at, p.id) < ($2, $3) \
                 ORDER BY p.created_at DESC, p.id DESC LIMIT $4"
            ))
            .bind(user.id)
            .bind(ts)
            .bind(id)
            .bind(limit)
            .fetch_all(&state.0.pool)
            .await?
        }
        None => {
            sqlx::query_as::<_, PostRow>(&format!(
                "SELECT {POST_COLUMNS} {POST_FROM}$1 {FEED_FILTER} \
                 ORDER BY p.created_at DESC, p.id DESC LIMIT $2"
            ))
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

    // Anuncios oficiales (FUN BROADCAST): tarjetas fijas al inicio del feed.
    let announcements: Vec<Announcement> = if first_page {
        let ann_rows: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT id::text, text, (EXTRACT(EPOCH FROM created_at))::bigint \
             FROM announcements WHERE active AND (expires_at IS NULL OR expires_at > now()) \
             ORDER BY created_at DESC LIMIT 5",
        )
        .fetch_all(&state.0.pool)
        .await
        .unwrap_or_default();
        ann_rows
            .into_iter()
            .map(|(id, text, created)| Announcement {
                id,
                text,
                created_at_unix: created,
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(encode(&ListPostsResponse {
        posts: rows.iter().map(PostRow::to_proto).collect(),
        next_cursor,
        has_more,
        online_users: state.0.presence.count(),
        announcements,
    }))
}

/// POST /v1/posts — crea una publicación (idempotente con Idempotency-Key).
pub async fn create(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    // Interruptor de emergencia: durante un ataque se pausa publicar.
    if state.0.kill.load(std::sync::atomic::Ordering::Relaxed) {
        return Err(FunError::Maintenance);
    }
    let user = auth::authenticate(&state, &headers).await?;
    // ¿Está cumpliendo un enfriamiento por abuso previo?
    crate::abuse::gate(&state, user.id)?;

    // Última IP conocida del autor: se actualiza en CADA intento de
    // publicación (no solo al crear la identidad) para que el ban en cascada
    // y el panel de moderación vean siempre la red desde la que se escribe
    // ahora. Fuera de la transacción: se registra aunque el post termine
    // rechazado por duplicado o idempotencia.
    let ip = crate::ipguard::client_ip(&headers, peer);
    sqlx::query("UPDATE users SET last_ip = $1 WHERE id = $2")
        .bind(ip.to_string())
        .bind(user.id)
        .execute(&state.0.pool)
        .await?;

    // Capa 1 — ráfaga: una publicación cada N segundos por identidad. Sin esto
    // un atacante con cupo disponible puede publicar "cada segundo".
    let burst = state.0.cfg.post_burst_seconds;
    if burst > 0
        && !state.0.limiter.check(
            &format!("postburst:{}", user.id),
            1,
            Duration::from_secs(burst),
        )
    {
        // Reintentar el abuso no es gratis: castigo progresivo.
        return Err(crate::abuse::penalize(&state, user.id, "publicar").await);
    }

    // Capa 2 — cupo por hora e identidad.
    let per_hour = state.0.cfg.post_limit_per_hour;
    if !state.0.limiter.check(
        &format!("post:{}", user.id),
        per_hour,
        Duration::from_secs(3600),
    ) {
        return Err(crate::abuse::penalize(&state, user.id, "publicar").await);
    }

    // Capa 3 — velocidad sostenida (publicaciones por minuto): alimenta la
    // escalera aunque la ráfaga esté desactivada por configuración.
    if state
        .0
        .velocity
        .over(user.id, state.0.cfg.velocity_posts_per_minute, 60)
    {
        return Err(crate::abuse::penalize(&state, user.id, "publicar").await);
    }

    let req = decode::<CreatePostRequest>(body).await?;

    // Capa 4 — prueba de trabajo (PoW): encarece el spam automatizado.
    crate::pow::verify(&state, &req.pow_challenge_id, req.pow_nonce)?;

    let content = clean_text(&req.content, state.0.cfg.post_max_chars)?;

    // Filtro de palabras del panel: se devuelve un error interno GENÉRICO,
    // idéntico al de un fallo real — el usuario no puede saber qué palabra
    // lo activó probando variaciones (anti-evasión por tanteo).
    if state.0.words.is_blocked(&content) {
        return Err(FunError::Internal);
    }

    let idem = req.idempotency_key.trim().to_string();
    if idem.len() > 128 {
        return Err(FunError::BadRequest(
            "clave de idempotencia demasiado larga".to_string(),
        ));
    }

    let mut tx = state.0.pool.begin().await?;

    // Idempotencia: si la clave ya existe, devolvemos el recurso original.
    if !idem.is_empty() {
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT resource_id FROM idempotency_keys \
             WHERE user_id = $1 AND endpoint = 'posts' AND idem_key = $2",
        )
        .bind(user.id)
        .bind(&idem)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some(pid) = existing {
            tx.rollback().await?;
            let row = fetch_post_row(&state, pid, user.id)
                .await?
                .ok_or(FunError::NotFound)?;
            return Ok(encode(&row.to_proto()));
        }
    }

    // Capa 5 — anti-duplicado: el mismo texto pegado muchas veces se rechaza.
    // Va DESPUÉS de la idempotencia: un reintento de red (misma clave) no es
    // spam y debe devolver el post original, no un 409.
    if state
        .0
        .dupes
        .seen(user.id, &content, state.0.cfg.duplicate_window_seconds)
    {
        tx.rollback().await?;
        return Err(FunError::Conflict(
            "ya publicaste exactamente ese contenido hace muy poco; cambia el texto".to_string(),
        ));
    }

    let inserted: (Uuid, time::OffsetDateTime) = sqlx::query_as(
        "INSERT INTO posts (author_id, content) VALUES ($1, $2) RETURNING id, created_at",
    )
    .bind(user.id)
    .bind(&content)
    .fetch_one(&mut *tx)
    .await?;

    if !idem.is_empty() {
        let res = sqlx::query(
            "INSERT INTO idempotency_keys (user_id, idem_key, endpoint, resource_id) \
             VALUES ($1, $2, 'posts', $3)",
        )
        .bind(user.id)
        .bind(&idem)
        .bind(inserted.0)
        .execute(&mut *tx)
        .await;

        // Carrera entre dos reintentos con la misma clave: gana el primero.
        if let Err(e) = res {
            if crate::error::is_unique_violation(&e) {
                tx.rollback().await?;
                let pid: Uuid = sqlx::query_scalar(
                    "SELECT resource_id FROM idempotency_keys \
                     WHERE user_id = $1 AND endpoint = 'posts' AND idem_key = $2",
                )
                .bind(user.id)
                .bind(&idem)
                .fetch_one(&state.0.pool)
                .await?;
                let row = fetch_post_row(&state, pid, user.id)
                    .await?
                    .ok_or(FunError::NotFound)?;
                return Ok(encode(&row.to_proto()));
            }
            return Err(e.into());
        }
    }

    tx.commit().await?;
    let row = fetch_post_row(&state, inserted.0, user.id)
        .await?
        .ok_or(FunError::Internal)?;
    Ok(encode(&row.to_proto()))
}

/// PATCH /v1/posts/:id — edita una publicación propia.
pub async fn edit(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> FunResult<Response> {
    let user = auth::authenticate(&state, &headers).await?;
    let pid = parse_uuid(&id)?;
    let req = decode::<EditPostRequest>(body).await?;
    let content = clean_text(&req.content, state.0.cfg.post_max_chars)?;

    let res = sqlx::query(
        "UPDATE posts SET content = $1, edited_at = now() \
         WHERE id = $2 AND author_id = $3 AND deleted_at IS NULL",
    )
    .bind(&content)
    .bind(pid)
    .bind(user.id)
    .execute(&state.0.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(post_not_found_or_forbidden(&state, pid, "editar").await);
    }

    let row = fetch_post_row(&state, pid, user.id)
        .await?
        .ok_or(FunError::Internal)?;
    Ok(encode(&row.to_proto()))
}

/// DELETE /v1/posts/:id — elimina (lógicamente) una publicación propia.
pub async fn delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> FunResult<Response> {
    let user = auth::authenticate(&state, &headers).await?;
    let pid = parse_uuid(&id)?;

    let res = sqlx::query(
        "UPDATE posts SET deleted_at = now() \
         WHERE id = $1 AND author_id = $2 AND deleted_at IS NULL",
    )
    .bind(pid)
    .bind(user.id)
    .execute(&state.0.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(post_not_found_or_forbidden(&state, pid, "eliminar").await);
    }

    Ok(encode(&Empty {}))
}

/// Distingue 404 de 403 al fallar una operación sobre un post ajeno/inexistente.
pub async fn post_not_found_or_forbidden(state: &AppState, pid: Uuid, action: &str) -> FunError {
    let alive: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM posts WHERE id = $1 AND deleted_at IS NULL")
            .bind(pid)
            .fetch_optional(&state.0.pool)
            .await
            .ok()
            .flatten();

    if alive.is_some() {
        FunError::Forbidden(format!("solo el autor puede {action} su publicación"))
    } else {
        FunError::NotFound
    }
}

/// Carga una publicación con el voto del espectador.
pub async fn fetch_post_row(
    state: &AppState,
    pid: Uuid,
    viewer: Uuid,
) -> FunResult<Option<PostRow>> {
    sqlx::query_as::<_, PostRow>(&format!(
        "SELECT {POST_COLUMNS} {POST_FROM}$2 WHERE p.id = $1"
    ))
    .bind(pid)
    .bind(viewer)
    .fetch_optional(&state.0.pool)
    .await
    .map_err(Into::into)
}
