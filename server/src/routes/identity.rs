//! FUN IDENTITY R1 — creación y recuperación de identidades anónimas,
//! nombre personalizado y rotación de sesiones.

use crate::auth::{self, AuthUser};
use crate::error::{FunError, FunResult};
use crate::ipguard::client_ip;
use crate::names;
use crate::proto::*;
use crate::routes::{decode, encode};
use crate::state::AppState;
use crate::validation::validate_display_name;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::Response;
use std::net::SocketAddr;
use std::time::Duration;
use uuid::Uuid;

type UserRow = (Uuid, String, bool, time::OffsetDateTime);

fn row_to_user(row: UserRow) -> User {
    User {
        id: row.0.to_string(),
        display_name: row.1,
        is_custom_name: row.2,
        created_at_unix: row.3.unix_timestamp(),
    }
}

const USER_COLUMNS: &str = "id, display_name, is_custom_name, created_at";

/// POST /v1/identity — crea una identidad anónima y su sesión.
pub async fn create(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    // Límite anti-creación-masiva por red, ANTES de decodificar el cuerpo:
    // incluso basura malformada consume el cupo del atacante. La IP solo
    // vive en memoria para este contador: nunca se registra en disco ni se
    // expone (tras el proxy de Render se toma de X-Forwarded-For).
    let ip = client_ip(&headers, addr);
    let ip_key = format!("identity:{ip}");
    let per_day = state.0.cfg.identity_limit_per_ip_per_day;
    if !state
        .0
        .limiter
        .check(&ip_key, per_day, Duration::from_secs(86_400))
    {
        return Err(FunError::TooManyRequests(
            "demasiadas identidades creadas desde esta red; inténtalo más tarde".to_string(),
        ));
    }

    // El cuerpo debe ser protobuf válido aunque el nonce sea opaco.
    decode::<CreateIdentityRequest>(body).await?;

    let recovery_key = auth::new_recovery_key();
    let recovery_hash = auth::hash_secret(&state.0.cfg.secret_pepper, &recovery_key);

    // Reintentos ante colisión de nombre (índice único en LOWER(display_name)).
    let mut user: Option<UserRow> = None;
    for _ in 0..8 {
        let name = names::generate();
        let res = sqlx::query_as::<_, UserRow>(&format!(
            "INSERT INTO users (display_name, is_custom_name, recovery_key_hash) \
                 VALUES ($1, FALSE, $2) ON CONFLICT (LOWER(display_name)) DO NOTHING \
                 RETURNING {USER_COLUMNS}"
        ))
        .bind(&name)
        .bind(&recovery_hash)
        .fetch_optional(&state.0.pool)
        .await?;
        if res.is_some() {
            user = res;
            break;
        }
    }
    let user = user.ok_or(FunError::Internal)?;

    // Vinculación a dispositivo (FUN SECURE R2): el hash del id se guarda en
    // el usuario y su sesión; la última IP queda como valor conocido para el
    // ban en cascada (nunca se registra en logs ni en la auditoría).
    let device_hash = auth::device_id_from(&headers)
        .map(|d| auth::hash_device(&state.0.cfg.secret_pepper, &d));
    if let Some(h) = &device_hash {
        sqlx::query("UPDATE users SET device_hash = $1, last_device_hash = $1, last_ip = $2 WHERE id = $3")
            .bind(h)
            .bind(ip.to_string())
            .bind(user.0)
            .execute(&state.0.pool)
            .await?;
    }

    let (token, expires) =
        auth::create_session(&state, user.0, device_hash.as_deref()).await?;

    Ok(encode(&IdentityResponse {
        user: Some(row_to_user(user)),
        session_token: token,
        session_expires_unix: expires,
        recovery_key,
    }))
}

/// POST /v1/identity/restore — recupera la identidad mediante la clave de
/// recuperación (hmac/pepper en servidor; la clave nunca se guarda en claro).
pub async fn restore(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    let ip = client_ip(&headers, addr);
    let ip_key = format!("identity:{ip}");
    let req = decode::<RestoreIdentityRequest>(body).await?;
    let key = req.recovery_key.trim().to_lowercase().replace(' ', "");
    if key.len() != 19 {
        return Err(FunError::BadRequest(
            "clave de recuperación no válida".to_string(),
        ));
    }

    let per_day = state.0.cfg.identity_limit_per_ip_per_day;
    if !state
        .0
        .limiter
        .check(&ip_key, per_day, Duration::from_secs(86_400))
    {
        return Err(FunError::TooManyRequests(
            "demasiados intentos desde esta red; inténtalo más tarde".to_string(),
        ));
    }

    let hash = auth::hash_secret(&state.0.cfg.secret_pepper, &key);
    let user: UserRow = sqlx::query_as(&format!(
        "SELECT {USER_COLUMNS} FROM users WHERE recovery_key_hash = $1 AND status = 'active'"
    ))
    .bind(&hash)
    .fetch_optional(&state.0.pool)
    .await?
    .ok_or(FunError::NotFound)?;

    // Rotación de sesiones: se revocan las sesiones previas al restaurar.
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user.0)
        .execute(&state.0.pool)
        .await?;

    // Restaurar RE-VINCULA el dispositivo: si el teléfono cambió o el token
    // fue robado, la clave de recuperación manda.
    let device_hash = auth::device_id_from(&headers)
        .map(|d| auth::hash_device(&state.0.cfg.secret_pepper, &d));
    if let Some(h) = &device_hash {
        sqlx::query("UPDATE users SET device_hash = $1, last_device_hash = $1, last_ip = $2 WHERE id = $3")
            .bind(h)
            .bind(ip.to_string())
            .bind(user.0)
            .execute(&state.0.pool)
            .await?;
    }

    let (token, expires) =
        auth::create_session(&state, user.0, device_hash.as_deref()).await?;
    Ok(encode(&IdentityResponse {
        user: Some(row_to_user(user)),
        session_token: token,
        session_expires_unix: expires,
        recovery_key: key,
    }))
}

/// POST /v1/identity/name — establece un nombre personalizado.
pub async fn set_name(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    let user: AuthUser = auth::authenticate(&state, &headers).await?;
    let req = decode::<UpdateNameRequest>(body).await?;
    let name = validate_display_name(&req.display_name)?;

    // Límite anti-abuso: renombrarse cuesta (índice único + moderación).
    if !state
        .0
        .limiter
        .check(&format!("name:{}", user.id), 5, Duration::from_secs(3600))
    {
        return Err(FunError::TooManyRequests(
            "cambias de nombre demasiado rápido; espera un rato".to_string(),
        ));
    }

    let res = sqlx::query(
        "UPDATE users SET display_name = $1, is_custom_name = TRUE, last_seen_at = now() \
         WHERE id = $2 AND status = 'active'",
    )
    .bind(&name)
    .bind(user.id)
    .execute(&state.0.pool)
    .await;

    match res {
        Ok(r) if r.rows_affected() == 1 => {}
        Ok(_) => return Err(FunError::NotFound),
        Err(e) if crate::error::is_unique_violation(&e) => {
            return Err(FunError::Conflict("ese nombre ya está en uso".to_string()));
        }
        Err(e) => return Err(e.into()),
    }

    let row: UserRow = sqlx::query_as(&format!("SELECT {USER_COLUMNS} FROM users WHERE id = $1"))
        .bind(user.id)
        .fetch_one(&state.0.pool)
        .await?;

    Ok(encode(&row_to_user(row)))
}

/// POST /v1/session/rotate — rota el token de sesión (revoca el actual).
pub async fn rotate_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> FunResult<Response> {
    decode::<RotateSessionRequest>(body).await?; // cuerpo vacío pero válido
    let user = auth::authenticate(&state, &headers).await?;

    // Límite anti-abuso de rotación de tokens.
    if !state.0.limiter.check(
        &format!("rotate:{}", user.id),
        10,
        Duration::from_secs(3600),
    ) {
        return Err(FunError::TooManyRequests(
            "demasiadas rotaciones de sesión; espera un rato".to_string(),
        ));
    }

    let mut tx = state.0.pool.begin().await?;
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE id = $1 AND revoked_at IS NULL")
        .bind(user.session_id)
        .execute(&mut *tx)
        .await?;

    let token = auth::new_token();
    let hash = auth::hash_secret(&state.0.cfg.secret_pepper, &token);
    // La sesión nueva hereda la vinculación al dispositivo actual.
    let device_hash =
        auth::device_id_from(&headers).map(|d| auth::hash_device(&state.0.cfg.secret_pepper, &d));
    let expires: (time::OffsetDateTime,) = sqlx::query_as(
        "INSERT INTO sessions (user_id, token_hash, expires_at, device_hash) \
         VALUES ($1, $2, now() + make_interval(days => $3), $4) RETURNING expires_at",
    )
    .bind(user.id)
    .bind(&hash)
    .bind(30i32)
    .bind(device_hash.as_deref())
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    Ok(encode(&SessionResponse {
        session_token: token,
        expires_unix: expires.0.unix_timestamp(),
    }))
}
