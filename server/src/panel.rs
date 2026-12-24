//! Panel de administración (FUN GUARD R2): interfaz web propia del servidor.
//!
//! Vive en una URL SECRETA y larga (ADMIN_PANEL_PATH, por defecto 64
//! caracteres aleatorios) para no ser descubrible por sondeo. La seguridad
//! REAL no es el secreto sino el login: solo entra una identidad con rol
//! admin/root autenticada con su clave de recuperación, y recibe una sesión
//! corta (1-8 h) separada de las sesiones de la app y revocable.
//!
//! Todo endpoint audita en `moderation_actions` con el autor (`actor_id`).
//! El HTML se sirve embebido (`panel.html`): sin CDN ni dependencias externas.

use crate::auth;
use crate::error::{FunError, FunResult};
use crate::ipguard::client_ip;
use crate::routes::query_param;
use crate::state::AppState;
use crate::validation::{clean_text, parse_uuid};
use axum::extract::{ConnectInfo, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Html;
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;
use time::OffsetDateTime;
use uuid::Uuid;

/// Router del panel SIN estado aplicado: se anida en el router principal
/// (que aplica `with_state` al final para todo, panel incluido).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(index))
        .route("/api/bootstrap", post(bootstrap))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me))
        .route("/api/metrics", get(metrics))
        .route("/api/reports", get(reports))
        .route("/api/reports/:id/status", post(set_report_status))
        .route("/api/content", post(delete_content))
        .route("/api/bans", get(bans_list).post(ban_user))
        .route("/api/unbans", post(unban_user))
        .route("/api/ipbans", post(add_ip_ban))
        .route("/api/ipbans/:id", delete(remove_ip_ban))
        .route("/api/devicebans", post(add_device_ban))
        .route("/api/devicebans/:hash", delete(remove_device_ban))
        .route("/api/killswitch", post(set_kill_switch))
        .route(
            "/api/announcements",
            get(announcements_list).post(announcement_create),
        )
        .route(
            "/api/announcements/:id",
            patch(announcement_toggle).delete(announcement_delete),
        )
        .route("/api/words", get(words_list).post(word_add))
        .route("/api/words/:id", delete(word_delete))
        .route("/api/admins", get(admins_list).post(admin_promote))
        .route("/api/admins/:user_id", delete(admin_demote))
}

// ---------- sesión del panel ----------

struct AdminSession {
    user_id: Uuid,
    display_name: String,
    role: String,
}

fn bearer(headers: &HeaderMap) -> FunResult<String> {
    let value = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| FunError::Unauthorized("falta la sesión del panel".to_string()))?;
    value
        .strip_prefix("Bearer ")
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| FunError::Unauthorized("sesión de panel no válida".to_string()))
}

/// Sesión de panel válida: token vigente, usuario activo con rol y sin bans.
async fn require_session(state: &AppState, headers: &HeaderMap) -> FunResult<AdminSession> {
    let token = bearer(headers)?;
    let hash = auth::hash_secret(&state.0.cfg.secret_pepper, &token);
    let row = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT u.id, u.display_name, u.role \
         FROM admin_sessions s JOIN users u ON u.id = s.admin_user_id \
         WHERE s.token_hash = $1 AND s.revoked_at IS NULL AND s.expires_at > now() \
           AND u.status = 'active' AND u.role IN ('admin', 'root') \
           AND NOT EXISTS (SELECT 1 FROM bans b WHERE b.user_id = u.id \
                           AND b.active AND (b.banned_until IS NULL OR b.banned_until > now()))",
    )
    .bind(&hash)
    .fetch_optional(&state.0.pool)
    .await?
    .ok_or_else(|| FunError::Unauthorized("sesión de panel no válida".to_string()))?;
    Ok(AdminSession {
        user_id: row.0,
        display_name: row.1,
        role: row.2,
    })
}

/// Auditoría con autor: quién hizo qué (actor_id).
async fn log_action(
    state: &AppState,
    actor: Uuid,
    action: &str,
    target_type: &str,
    target_id: Uuid,
    reason: Option<&str>,
) -> FunResult<()> {
    sqlx::query(
        "INSERT INTO moderation_actions (action, target_type, target_id, reason, actor_id) \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(reason)
    .bind(actor)
    .execute(&state.0.pool)
    .await?;
    Ok(())
}

// ---------- página y sesión ----------

/// GET / — la página del panel (embebida, sin recursos externos). Es
/// `pub(crate)` porque el router principal también la sirve en la variante
/// de la URL con slash final, que `nest` no cubre.
pub(crate) async fn index() -> Html<&'static str> {
    Html(include_str!("panel.html"))
}

#[derive(Deserialize)]
struct RecoveryBody {
    recovery_key: String,
}

/// POST /api/bootstrap — crea el PRIMER administrador raíz. Doble verificación:
/// exige el ADMIN_TOKEN del entorno y solo funciona mientras no exista raíz.
async fn bootstrap(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<RecoveryBody>,
) -> FunResult<Json<Value>> {
    auth::require_admin(&state, &headers).await?;
    let root: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE role = 'root' LIMIT 1")
        .fetch_optional(&state.0.pool)
        .await?;
    if root.is_some() {
        return Err(FunError::Forbidden(
            "ya existe un administrador raíz: gestiona los administradores desde el panel"
                .to_string(),
        ));
    }
    let key = body.recovery_key.trim().to_lowercase().replace(' ', "");
    if key.len() != 19 {
        return Err(FunError::BadRequest(
            "clave de recuperación no válida".to_string(),
        ));
    }
    let hash = auth::hash_secret(&state.0.cfg.secret_pepper, &key);
    let promoted: Option<Uuid> = sqlx::query_scalar(
        "UPDATE users SET role = 'root' \
         WHERE recovery_key_hash = $1 AND status = 'active' RETURNING id",
    )
    .bind(&hash)
    .fetch_optional(&state.0.pool)
    .await?;
    let Some(user_id) = promoted else {
        return Err(FunError::NotFound);
    };
    log_action(&state, user_id, "bootstrap_root", "admin", user_id, None).await?;
    Ok(Json(json!({"ok": true})))
}

/// POST /api/login — abre sesión de panel con la clave de recuperación de una
/// identidad con rol admin/root. Límite estricto por IP: 5 intentos por minuto.
async fn login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(body): Json<RecoveryBody>,
) -> FunResult<Json<Value>> {
    let ip = client_ip(&headers, peer);
    if !state
        .0
        .limiter
        .check(&format!("panellogin:{ip}"), 5, Duration::from_secs(60))
    {
        return Err(FunError::RateLimited(
            "demasiados intentos de acceso; espera un minuto".to_string(),
            60,
        ));
    }

    let key = body.recovery_key.trim().to_lowercase().replace(' ', "");
    if key.len() != 19 {
        return Err(FunError::Unauthorized(
            "credenciales no válidas".to_string(),
        ));
    }
    let hash = auth::hash_secret(&state.0.cfg.secret_pepper, &key);
    let admin: Option<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, display_name, role FROM users \
         WHERE recovery_key_hash = $1 AND status = 'active' AND role IN ('admin', 'root') \
           AND NOT EXISTS (SELECT 1 FROM bans b WHERE b.user_id = users.id \
                           AND b.active AND (b.banned_until IS NULL OR b.banned_until > now()))",
    )
    .bind(&hash)
    .fetch_optional(&state.0.pool)
    .await?;
    let Some((user_id, display_name, role)) = admin else {
        return Err(FunError::Unauthorized(
            "credenciales no válidas".to_string(),
        ));
    };

    // Token opaco de 256 bits; en BD solo su hash. Expiración corta.
    let token = auth::new_token();
    let token_hash = auth::hash_secret(&state.0.cfg.secret_pepper, &token);
    sqlx::query(
        "INSERT INTO admin_sessions (admin_user_id, token_hash, expires_at) \
         VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(user_id)
    .bind(&token_hash)
    .bind(state.0.cfg.admin_session_hours as i32)
    .execute(&state.0.pool)
    .await?;
    log_action(&state, user_id, "panel_login", "panel", user_id, None).await?;

    let expires =
        OffsetDateTime::now_utc() + time::Duration::hours(state.0.cfg.admin_session_hours);
    Ok(Json(json!({
        "token": token,
        "role": role,
        "display_name": display_name,
        "expires_unix": expires.unix_timestamp(),
    })))
}

/// POST /api/logout — revoca la sesión actual.
async fn logout(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Json<Value>> {
    let token = bearer(&headers)?;
    let hash = auth::hash_secret(&state.0.cfg.secret_pepper, &token);
    sqlx::query("UPDATE admin_sessions SET revoked_at = now() WHERE token_hash = $1")
        .bind(&hash)
        .execute(&state.0.pool)
        .await?;
    Ok(Json(json!({"ok": true})))
}

/// GET /api/me — ¿quién soy? (valida la sesión).
async fn me(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Json<Value>> {
    let s = require_session(&state, &headers).await?;
    Ok(Json(json!({
        "display_name": s.display_name,
        "role": s.role,
    })))
}

// ---------- métricas ----------

/// GET /api/metrics — salud de la plataforma: presencia, volúmenes, 429,
/// sospechosos (quienes más publicaron en la última hora).
async fn metrics(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Json<Value>> {
    let _admin = require_session(&state, &headers).await?;

    let (users_total, posts_total, comments_total, reports_open): (i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT (SELECT COUNT(*) FROM users WHERE status = 'active'), \
                    (SELECT COUNT(*) FROM posts WHERE deleted_at IS NULL), \
                    (SELECT COUNT(*) FROM comments WHERE deleted_at IS NULL), \
                    (SELECT COUNT(*) FROM reports WHERE status = 'open')",
        )
        .fetch_one(&state.0.pool)
        .await?;
    let posts_last_hour: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM posts WHERE created_at > now() - interval '1 hour'",
    )
    .fetch_one(&state.0.pool)
    .await?;
    let posts_last_5min: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM posts WHERE created_at > now() - interval '5 minutes'",
    )
    .fetch_one(&state.0.pool)
    .await?;
    let suspects: Vec<(String, i64)> = sqlx::query_as(
        "SELECT u.display_name, COUNT(p.id)::bigint AS n \
         FROM posts p JOIN users u ON u.id = p.author_id \
         WHERE p.created_at > now() - interval '1 hour' \
         GROUP BY u.display_name ORDER BY n DESC LIMIT 10",
    )
    .fetch_all(&state.0.pool)
    .await?;

    Ok(Json(json!({
        "online_users": state.0.presence.count(),
        "users_total": users_total,
        "posts_total": posts_total,
        "comments_total": comments_total,
        "reports_open": reports_open,
        "posts_last_hour": posts_last_hour,
        "posts_last_5min": posts_last_5min,
        "rate_limited_429": state.0.metrics.requests_429.load(std::sync::atomic::Ordering::Relaxed),
        "started_unix": state.0.metrics.started_unix,
        "kill_posts": state.0.kill.load(std::sync::atomic::Ordering::Relaxed),
        "pow_difficulty_bits": state.0.cfg.pow_difficulty_bits,
        "suspects": suspects
            .into_iter()
            .map(|(name, n)| json!({"name": name, "posts": n}))
            .collect::<Vec<_>>(),
    })))
}

// ---------- reportes ----------

#[derive(sqlx::FromRow)]
struct ReportRow {
    id: Uuid,
    target_type: String,
    target_id: Option<Uuid>,
    reason: i16,
    status: String,
    reporter_name: String,
    author_name: Option<String>,
    content_preview: Option<String>,
    created_unix: i64,
}

/// GET /api/reports?status= — cola de moderación.
async fn reports(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> FunResult<Json<Value>> {
    let _admin = require_session(&state, &headers).await?;
    let status = query_param(&params, "status").unwrap_or_default();
    let where_clause = if status.is_empty() {
        String::new()
    } else if ["open", "reviewed", "actioned", "dismissed"].contains(&status.as_str()) {
        format!("WHERE r.status = '{status}'")
    } else {
        return Err(FunError::BadRequest("estado no válido".to_string()));
    };

    let rows: Vec<ReportRow> = sqlx::query_as(&format!(
        "SELECT r.id, r.target_type, COALESCE(r.post_id, r.comment_id) AS target_id, \
                r.reason, r.status, u.display_name AS reporter_name, \
                au.display_name AS author_name, \
                SUBSTRING(COALESCE(p.content, c.content) FROM 1 FOR 160) AS content_preview, \
                (EXTRACT(EPOCH FROM r.created_at))::bigint AS created_unix \
         FROM reports r \
         JOIN users u ON u.id = r.reporter_id \
         LEFT JOIN posts p ON p.id = r.post_id \
         LEFT JOIN comments c ON c.id = r.comment_id \
         LEFT JOIN users au ON au.id = COALESCE(p.author_id, c.author_id) \
         {where_clause} ORDER BY r.created_at DESC LIMIT 200"
    ))
    .fetch_all(&state.0.pool)
    .await?;

    let list: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            json!({
                "id": r.id.to_string(),
                "target_type": r.target_type,
                "target_id": r.target_id.map(|u| u.to_string()).unwrap_or_default(),
                "reason": r.reason,
                "status": r.status,
                "reporter_name": r.reporter_name,
                "author_name": r.author_name.unwrap_or_default(),
                "content_preview": r.content_preview.unwrap_or_default(),
                "created_unix": r.created_unix,
            })
        })
        .collect();
    Ok(Json(json!({"reports": list})))
}

#[derive(Deserialize)]
struct StatusBody {
    status: String,
}

/// POST /api/reports/:id/status
async fn set_report_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<StatusBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    if !["open", "reviewed", "actioned", "dismissed"].contains(&body.status.as_str()) {
        return Err(FunError::BadRequest("estado no válido".to_string()));
    }
    let report_id = parse_uuid(&id)?;
    let res = sqlx::query("UPDATE reports SET status = $1 WHERE id = $2")
        .bind(&body.status)
        .bind(report_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    log_action(
        &state,
        admin.user_id,
        "set_report_status",
        "report",
        report_id,
        Some(&body.status),
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

// ---------- contenido ----------

#[derive(Deserialize)]
struct ContentBody {
    target_type: String,
    target_id: String,
    reason: Option<String>,
}

/// POST /api/content — elimina una publicación o comentario (borrado lógico).
async fn delete_content(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ContentBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let target_id = parse_uuid(&body.target_id)?;
    let reason = match body
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
    {
        Some(r) => Some(clean_text(r, 200)?),
        None => None,
    };

    match body.target_type.as_str() {
        "post" => {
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
            log_action(
                &state,
                admin.user_id,
                "delete_post",
                "post",
                target_id,
                reason.as_deref(),
            )
            .await?;
        }
        "comment" => {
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
                admin.user_id,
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
            ))
        }
    }
    Ok(Json(json!({"ok": true})))
}

// ---------- suspensiones ----------

/// GET /api/bans — suspensiones activas (usuarios, redes y dispositivos).
async fn bans_list(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Json<Value>> {
    let _admin = require_session(&state, &headers).await?;

    let user_rows: Vec<(Uuid, Uuid, String, String, Option<OffsetDateTime>, i64)> = sqlx::query_as(
        "SELECT b.id, b.user_id, u.display_name, b.reason, b.banned_until, \
                (EXTRACT(EPOCH FROM b.created_at))::bigint \
         FROM bans b JOIN users u ON u.id = b.user_id \
         WHERE b.active AND (b.banned_until IS NULL OR b.banned_until > now()) \
         ORDER BY b.created_at DESC LIMIT 100",
    )
    .fetch_all(&state.0.pool)
    .await?;
    let ip_rows: Vec<(Uuid, String, String, Option<OffsetDateTime>, i64)> = sqlx::query_as(
        "SELECT id, cidr, reason, expires_at, (EXTRACT(EPOCH FROM created_at))::bigint \
         FROM ip_bans WHERE active ORDER BY created_at DESC LIMIT 100",
    )
    .fetch_all(&state.0.pool)
    .await?;
    let device_rows: Vec<(String, String, Option<OffsetDateTime>, i64)> = sqlx::query_as(
        "SELECT device_hash, reason, expires_at, (EXTRACT(EPOCH FROM created_at))::bigint \
         FROM device_bans WHERE expires_at IS NULL OR expires_at > now() \
         ORDER BY created_at DESC LIMIT 100",
    )
    .fetch_all(&state.0.pool)
    .await?;

    let users: Vec<Value> = user_rows
        .into_iter()
        .map(|(id, user_id, name, reason, until, created)| {
            json!({
                "id": id.to_string(),
                "user_id": user_id.to_string(),
                "who": name,
                "reason": reason,
                "until_unix": until.map(|u| u.unix_timestamp()).unwrap_or(0),
                "created_unix": created,
            })
        })
        .collect();
    let ips: Vec<Value> = ip_rows
        .into_iter()
        .map(|(id, cidr, reason, until, created)| {
            json!({
                "id": id.to_string(),
                "cidr": cidr,
                "reason": reason,
                "until_unix": until.map(|u| u.unix_timestamp()).unwrap_or(0),
                "created_unix": created,
            })
        })
        .collect();
    let devices: Vec<Value> = device_rows
        .into_iter()
        .map(|(hash, reason, until, created)| {
            json!({
                "hash": hash,
                "reason": reason,
                "until_unix": until.map(|u| u.unix_timestamp()).unwrap_or(0),
                "created_unix": created,
            })
        })
        .collect();
    Ok(Json(
        json!({"users": users, "ips": ips, "devices": devices}),
    ))
}

#[derive(Deserialize)]
struct BanBody {
    user_id: String,
    reason: String,
    until_unix: i64,
}

/// POST /api/bans — suspende a una identidad con revocación inmediata de
/// sesiones y ban en cascada (dispositivo + última IP conocida).
async fn ban_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BanBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let user_id = parse_uuid(&body.user_id)?;
    let reason = clean_text(&body.reason, 200)?;

    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE id = $1 AND status = 'active'")
            .bind(user_id)
            .fetch_optional(&state.0.pool)
            .await?;
    if exists.is_none() {
        return Err(FunError::NotFound);
    }

    let until_secs = if body.until_unix <= 0 {
        None
    } else {
        let secs = body.until_unix - OffsetDateTime::now_utc().unix_timestamp();
        if secs <= 0 {
            return Err(FunError::BadRequest("la fecha de fin ya pasó".to_string()));
        }
        Some(secs)
    };
    crate::abuse::apply_ban(&state, user_id, &reason, until_secs).await?;
    log_action(
        &state,
        admin.user_id,
        "ban_user",
        "user",
        user_id,
        Some(&reason),
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct UnbanBody {
    user_id: String,
}

/// POST /api/unbans — levanta las suspensiones de una identidad.
async fn unban_user(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UnbanBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let user_id = parse_uuid(&body.user_id)?;
    let res = sqlx::query("UPDATE bans SET active = FALSE WHERE user_id = $1 AND active")
        .bind(user_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    log_action(&state, admin.user_id, "unban_user", "user", user_id, None).await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct IpBanBody {
    cidr: String,
    reason: String,
    until_unix: i64,
}

/// POST /api/ipbans — banea una red (CIDR IPv4 o IPv6 exacta).
async fn add_ip_ban(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<IpBanBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let cidr = body.cidr.trim().to_string();
    if !crate::ipbans::Blacklist::valid_cidr(&cidr) {
        return Err(FunError::BadRequest(
            "CIDR no válido (usa 203.0.113.0/24 o una IPv6 con /128)".to_string(),
        ));
    }
    let until = parse_until(body.until_unix)?;
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO ip_bans (cidr, reason, expires_at) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(&cidr)
    .bind(body.reason.trim())
    .bind(until)
    .fetch_one(&state.0.pool)
    .await?;
    state.0.blacklist.load(&state.0.pool).await;
    log_action(
        &state,
        admin.user_id,
        "add_ip_ban",
        "ip_ban",
        id,
        Some(&cidr),
    )
    .await?;
    Ok(Json(json!({"ok": true, "id": id.to_string()})))
}

/// DELETE /api/ipbans/:id
async fn remove_ip_ban(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let ban_id = parse_uuid(&id)?;
    let res = sqlx::query("UPDATE ip_bans SET active = FALSE WHERE id = $1")
        .bind(ban_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    state.0.blacklist.load(&state.0.pool).await;
    log_action(
        &state,
        admin.user_id,
        "remove_ip_ban",
        "ip_ban",
        ban_id,
        None,
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct DeviceBanBody {
    device_hash: String,
    reason: String,
    until_unix: i64,
}

/// POST /api/devicebans — banea un dispositivo por su HASH.
async fn add_device_ban(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<DeviceBanBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let hash = body.device_hash.trim().to_lowercase();
    let is_hex64 = hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit());
    if !is_hex64 {
        return Err(FunError::BadRequest(
            "device_hash debe ser un SHA-256 en hex (64 caracteres)".to_string(),
        ));
    }
    let until = parse_until(body.until_unix)?;
    sqlx::query(
        "INSERT INTO device_bans (device_hash, reason, expires_at) VALUES ($1, $2, $3) \
         ON CONFLICT (device_hash) DO UPDATE SET reason = $2, expires_at = $3",
    )
    .bind(&hash)
    .bind(body.reason.trim())
    .bind(until)
    .execute(&state.0.pool)
    .await?;
    state.0.blacklist.load(&state.0.pool).await;
    log_action(
        &state,
        admin.user_id,
        "add_device_ban",
        "device_ban",
        Uuid::nil(),
        Some(&hash),
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// DELETE /api/devicebans/:hash
async fn remove_device_ban(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(hash): Path<String>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let hash = hash.trim().to_lowercase();
    let res = sqlx::query("DELETE FROM device_bans WHERE device_hash = $1")
        .bind(&hash)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    state.0.blacklist.load(&state.0.pool).await;
    log_action(
        &state,
        admin.user_id,
        "remove_device_ban",
        "device_ban",
        Uuid::nil(),
        Some(&hash),
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

// ---------- interruptor de emergencia ----------

#[derive(Deserialize)]
struct KillSwitchBody {
    enabled: bool,
    reason: Option<String>,
}

/// POST /api/killswitch — pausa o reactiva publicaciones y comentarios en vivo.
async fn set_kill_switch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<KillSwitchBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    state
        .0
        .kill
        .store(body.enabled, std::sync::atomic::Ordering::Relaxed);
    let detail = match body
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
    {
        Some(r) => format!(
            "{}: {r}",
            if body.enabled { "pausado" } else { "reanudado" }
        ),
        None => {
            if body.enabled {
                "pausado".to_string()
            } else {
                "reanudado".to_string()
            }
        }
    };
    log_action(
        &state,
        admin.user_id,
        "kill_switch",
        "server",
        Uuid::nil(),
        Some(&detail),
    )
    .await?;
    Ok(Json(json!({"ok": true, "kill_posts": body.enabled})))
}

// ---------- anuncios ----------

/// GET /api/announcements — anuncios gestionados desde el panel.
async fn announcements_list(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> FunResult<Json<Value>> {
    let _admin = require_session(&state, &headers).await?;
    let rows: Vec<(Uuid, String, bool, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, text, active, (EXTRACT(EPOCH FROM created_at))::bigint, \
                (EXTRACT(EPOCH FROM expires_at))::bigint \
         FROM announcements ORDER BY created_at DESC LIMIT 100",
    )
    .fetch_all(&state.0.pool)
    .await?;
    let list: Vec<Value> = rows
        .into_iter()
        .map(|(id, text, active, created, expires)| {
            json!({
                "id": id.to_string(),
                "text": text,
                "active": active,
                "created_unix": created,
                "expires_unix": expires.unwrap_or(0),
            })
        })
        .collect();
    Ok(Json(json!({"announcements": list})))
}

#[derive(Deserialize)]
struct AnnouncementBody {
    text: String,
    expires_unix: Option<i64>,
}

/// POST /api/announcements — publica un anuncio (tarjeta fija del feed).
async fn announcement_create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AnnouncementBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let text = clean_text(&body.text, 500)?;
    if text.chars().count() < 4 {
        return Err(FunError::BadRequest(
            "el anuncio es demasiado corto".to_string(),
        ));
    }
    let expires = match body.expires_unix {
        Some(unix) if unix > 0 => Some(
            OffsetDateTime::from_unix_timestamp(unix)
                .map_err(|_| FunError::BadRequest("fecha de caducidad no válida".to_string()))?,
        ),
        _ => None,
    };
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO announcements (text, expires_at, created_by) \
         VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(&text)
    .bind(expires)
    .bind(admin.user_id)
    .fetch_one(&state.0.pool)
    .await?;
    let preview: String = text.chars().take(120).collect();
    log_action(
        &state,
        admin.user_id,
        "create_announcement",
        "announcement",
        id,
        Some(&preview),
    )
    .await?;
    Ok(Json(json!({"ok": true, "id": id.to_string()})))
}

#[derive(Deserialize)]
struct ToggleBody {
    active: bool,
}

/// PATCH /api/announcements/:id — activa o desactiva un anuncio.
async fn announcement_toggle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ToggleBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let ann_id = parse_uuid(&id)?;
    let res = sqlx::query("UPDATE announcements SET active = $2 WHERE id = $1")
        .bind(ann_id)
        .bind(body.active)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    log_action(
        &state,
        admin.user_id,
        if body.active {
            "enable_announcement"
        } else {
            "disable_announcement"
        },
        "announcement",
        ann_id,
        None,
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// DELETE /api/announcements/:id
async fn announcement_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let ann_id = parse_uuid(&id)?;
    let res = sqlx::query("DELETE FROM announcements WHERE id = $1")
        .bind(ann_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    log_action(
        &state,
        admin.user_id,
        "delete_announcement",
        "announcement",
        ann_id,
        None,
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

// ---------- filtro de palabras ----------

/// GET /api/words — lista del filtro de palabras.
async fn words_list(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Json<Value>> {
    let _admin = require_session(&state, &headers).await?;
    let rows: Vec<(Uuid, String, i64)> = sqlx::query_as(
        "SELECT id, word, (EXTRACT(EPOCH FROM created_at))::bigint \
         FROM word_filter ORDER BY word LIMIT 500",
    )
    .fetch_all(&state.0.pool)
    .await?;
    let list: Vec<Value> = rows
        .into_iter()
        .map(|(id, word, created)| {
            json!({"id": id.to_string(), "word": word, "created_unix": created})
        })
        .collect();
    Ok(Json(json!({"words": list})))
}

#[derive(Deserialize)]
struct WordBody {
    word: String,
}

/// POST /api/words — añade una palabra al filtro. El rechazo en la app es un
/// error genérico: el usuario nunca sabe cuál palabra lo activó.
async fn word_add(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<WordBody>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let word = body.word.trim().to_lowercase();
    let len = word.chars().count();
    if !(2..=64).contains(&len) {
        return Err(FunError::BadRequest(
            "la palabra debe tener entre 2 y 64 caracteres".to_string(),
        ));
    }
    let inserted: Option<(Uuid,)> = sqlx::query_as(
        "INSERT INTO word_filter (word, added_by) VALUES ($1, $2) \
         ON CONFLICT (word) DO NOTHING RETURNING id",
    )
    .bind(&word)
    .bind(admin.user_id)
    .fetch_optional(&state.0.pool)
    .await?;
    let Some((id,)) = inserted else {
        return Err(FunError::Conflict(
            "esa palabra ya está en el filtro".to_string(),
        ));
    };
    state.0.words.load(&state.0.pool).await;
    log_action(
        &state,
        admin.user_id,
        "add_word",
        "word_filter",
        id,
        Some(&word),
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// DELETE /api/words/:id
async fn word_delete(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> FunResult<Json<Value>> {
    let admin = require_session(&state, &headers).await?;
    let word_id = parse_uuid(&id)?;
    let res = sqlx::query("DELETE FROM word_filter WHERE id = $1")
        .bind(word_id)
        .execute(&state.0.pool)
        .await?;
    if res.rows_affected() == 0 {
        return Err(FunError::NotFound);
    }
    state.0.words.load(&state.0.pool).await;
    log_action(
        &state,
        admin.user_id,
        "remove_word",
        "word_filter",
        word_id,
        None,
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

// ---------- administradores (solo raíz) ----------

/// GET /api/admins — lista los administradores (exclusivo del raíz).
async fn admins_list(State(state): State<AppState>, headers: HeaderMap) -> FunResult<Json<Value>> {
    require_root(&state, &headers).await?;
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, display_name, role FROM users \
         WHERE role IN ('admin', 'root') AND status = 'active' \
         ORDER BY role DESC, display_name LIMIT 100",
    )
    .fetch_all(&state.0.pool)
    .await?;
    let list: Vec<Value> = rows
        .into_iter()
        .map(|(id, name, role)| json!({"id": id.to_string(), "display_name": name, "role": role}))
        .collect();
    Ok(Json(json!({"admins": list})))
}

#[derive(Deserialize)]
struct PromoteBody {
    user_id: String,
}

/// POST /api/admins — convierte a un usuario en administrador (solo raíz).
async fn admin_promote(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<PromoteBody>,
) -> FunResult<Json<Value>> {
    let admin = require_root(&state, &headers).await?;
    let user_id = parse_uuid(&body.user_id)?;
    let promoted: Option<Uuid> = sqlx::query_scalar(
        "UPDATE users SET role = 'admin' \
         WHERE id = $1 AND status = 'active' AND role = 'user' RETURNING id",
    )
    .bind(user_id)
    .fetch_optional(&state.0.pool)
    .await?;
    if promoted.is_none() {
        return Err(FunError::Conflict(
            "no se pudo promover (¿ya es admin o no existe?)".to_string(),
        ));
    }
    log_action(
        &state,
        admin.user_id,
        "promote_admin",
        "admin",
        user_id,
        Some("nuevo admin"),
    )
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// DELETE /api/admins/:user_id — quita el rol de administrador (solo raíz).
async fn admin_demote(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(user_id): Path<String>,
) -> FunResult<Json<Value>> {
    let admin = require_root(&state, &headers).await?;
    let target = parse_uuid(&user_id)?;
    if target == admin.user_id {
        return Err(FunError::BadRequest(
            "no puedes quitarte el rol a ti mismo".to_string(),
        ));
    }
    let demoted: Option<Uuid> = sqlx::query_scalar(
        "UPDATE users SET role = 'user' WHERE id = $1 AND role = 'admin' RETURNING id",
    )
    .bind(target)
    .fetch_optional(&state.0.pool)
    .await?;
    if demoted.is_none() {
        return Err(FunError::Conflict("no es administrador".to_string()));
    }
    // Sus sesiones de panel dejan de servir al instante.
    sqlx::query("DELETE FROM admin_sessions WHERE admin_user_id = $1")
        .bind(target)
        .execute(&state.0.pool)
        .await?;
    log_action(&state, admin.user_id, "demote_admin", "admin", target, None).await?;
    Ok(Json(json!({"ok": true})))
}

/// Sesión válida Y de raíz (para gestionar otros administradores).
async fn require_root(state: &AppState, headers: &HeaderMap) -> FunResult<AdminSession> {
    let s = require_session(state, headers).await?;
    if s.role != "root" {
        return Err(FunError::Forbidden(
            "esta acción es exclusiva del administrador raíz".to_string(),
        ));
    }
    Ok(s)
}

/// Fecha de fin desde unix (0 o negativo = permanente = NULL).
fn parse_until(unix: i64) -> FunResult<Option<OffsetDateTime>> {
    if unix <= 0 {
        return Ok(None);
    }
    OffsetDateTime::from_unix_timestamp(unix)
        .map(Some)
        .map_err(|_| FunError::BadRequest("fecha de fin no válida".to_string()))
}
