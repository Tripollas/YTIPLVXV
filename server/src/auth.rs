//! Autenticación con tokens opacos (FUN SECURE R1).
//!
//! - El token en claro solo existe en la respuesta y en el dispositivo.
//! - En la base de datos se guarda SHA-256(pepper, token).
//! - Sesiones con expiración de 30 días y renovación deslizante.
//! - Rotación y revocación explícitas (rotate_session, restore, bans).
//! - La identidad pública (nombre) NUNCA se usa para autenticar.

use crate::error::{FunError, FunResult};
use crate::state::AppState;
use axum::http::HeaderMap;
use sha2::{Digest, Sha256};
use time::OffsetDateTime;
use uuid::Uuid;

pub struct AuthUser {
    pub id: Uuid,
    pub display_name: String,
    pub is_custom_name: bool,
    pub session_id: Uuid,
}

const SESSION_DAYS: i64 = 30;
const RENEW_THRESHOLD_DAYS: i64 = 7;

pub fn hash_secret(pepper: &str, value: &str) -> String {
    let mut h = Sha256::new();
    h.update(pepper.as_bytes());
    h.update(b":");
    h.update(value.as_bytes());
    hex::encode(h.finalize())
}

/// Token de sesión: 32 bytes aleatorios en hexadecimal.
pub fn new_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Clave de recuperación con formato xxxx-xxxx-xxxx-xxxx.
pub fn new_recovery_key() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut bytes);
    let s = hex::encode(bytes);
    format!("{}-{}-{}-{}", &s[0..4], &s[4..8], &s[8..12], &s[12..16])
}

fn bearer(headers: &HeaderMap) -> FunResult<String> {
    let value = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| FunError::Unauthorized("falta la cabecera Authorization".to_string()))?;
    value
        .strip_prefix("Bearer ")
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .ok_or_else(|| FunError::Unauthorized("formato de token no válido".to_string()))
}

/// Autentica a partir de la cabecera HTTP (incluye la vinculación a
/// dispositivo).
pub async fn authenticate(state: &AppState, headers: &HeaderMap) -> FunResult<AuthUser> {
    let token = bearer(headers)?;
    let user = authenticate_token(state, &token).await?;
    device_bind(state, headers, user.id).await?;
    Ok(user)
}

/// Id de dispositivo declarado por el cliente (cabecera X-Fun-Device).
/// Opcional: sin cabecera, la vinculación no se aplica (compatibilidad).
pub fn device_id_from(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-fun-device")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 128)
}

/// Hash del id de dispositivo (SHA-256(pepper, id)): el id en claro nunca
/// llega a la base de datos ni a la lista de bans.
pub fn hash_device(pepper: &str, device: &str) -> String {
    hash_secret(pepper, device)
}

/// Vinculación suave sesión↔dispositivo (FUN SECURE R2):
/// - Primera petición con cabecera: el usuario ADOPTA el dispositivo.
/// - Ya vinculado: otro dispositivo implica token robado → 403.
/// - Restaurar la identidad con la clave de recuperación re-vincula.
async fn device_bind(state: &AppState, headers: &HeaderMap, user_id: Uuid) -> FunResult<()> {
    let Some(device) = device_id_from(headers) else {
        return Ok(());
    };
    let hash = hash_device(&state.0.cfg.secret_pepper, &device);
    let bound: Option<Option<String>> =
        sqlx::query_scalar("SELECT device_hash FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&state.0.pool)
            .await?;
    match bound {
        // El usuario ya no existe (raro tras autenticar) o no hay cabecera.
        None => Ok(()),
        // Aún sin vincular: se adopta este dispositivo (solo si sigue libre).
        Some(None) => {
            sqlx::query(
                "UPDATE users SET device_hash = $1, last_device_hash = $1 \
                 WHERE id = $2 AND device_hash IS NULL",
            )
            .bind(&hash)
            .bind(user_id)
            .execute(&state.0.pool)
            .await?;
            Ok(())
        }
        Some(Some(existing)) if existing == hash => Ok(()),
        Some(Some(_)) => Err(FunError::Forbidden(
            "esta sesión está vinculada a otro dispositivo; usa tu clave de \
             recuperación para restaurarla"
                .to_string(),
        )),
    }
}

/// Autentica un token directo (usado por los WebSockets).
pub async fn authenticate_token(state: &AppState, token: &str) -> FunResult<AuthUser> {
    let hash = hash_secret(&state.0.cfg.secret_pepper, token);

    let row = sqlx::query_as::<_, (Uuid, Uuid, String, bool, OffsetDateTime)>(
        "SELECT s.id, u.id, u.display_name, u.is_custom_name, s.expires_at \
         FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = $1 AND s.revoked_at IS NULL AND s.expires_at > now()",
    )
    .bind(&hash)
    .fetch_optional(&state.0.pool)
    .await?
    .ok_or(FunError::Unauthorized("sesión no válida".to_string()))?;

    // Comprobación de suspensión activa.
    let ban: Option<(Option<OffsetDateTime>, String)> = sqlx::query_as(
        "SELECT banned_until, reason FROM bans \
         WHERE user_id = $1 AND active AND (banned_until IS NULL OR banned_until > now()) \
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(row.1)
    .fetch_optional(&state.0.pool)
    .await?;
    if let Some((until, reason)) = ban {
        return Err(FunError::Banned { reason, until });
    }

    // Presencia (en memoria, 120 s de ventana).
    state.0.presence.touch(row.1);

    // Renovación deslizante: si quedan menos de 7 días, extender a 30.
    if row.4 < OffsetDateTime::now_utc() + time::Duration::days(RENEW_THRESHOLD_DAYS) {
        sqlx::query(
            "UPDATE sessions SET expires_at = now() + make_interval(days => $1) WHERE id = $2",
        )
        .bind(SESSION_DAYS as i32)
        .bind(row.0)
        .execute(&state.0.pool)
        .await?;
    } else {
        sqlx::query("UPDATE sessions SET last_used_at = now() WHERE id = $1")
            .bind(row.0)
            .execute(&state.0.pool)
            .await?;
    }

    Ok(AuthUser {
        id: row.1,
        display_name: row.2,
        is_custom_name: row.3,
        session_id: row.0,
    })
}

/// Crea una sesión nueva para un usuario y devuelve (token, expiración unix).
/// `device_hash` asocia la sesión al dispositivo que la creó.
pub async fn create_session(
    state: &AppState,
    user_id: Uuid,
    device_hash: Option<&str>,
) -> FunResult<(String, i64)> {
    let token = new_token();
    let hash = hash_secret(&state.0.cfg.secret_pepper, &token);
    let expires: (OffsetDateTime,) = sqlx::query_as(
        "INSERT INTO sessions (user_id, token_hash, expires_at, device_hash) \
         VALUES ($1, $2, now() + make_interval(days => $3), $4) RETURNING expires_at",
    )
    .bind(user_id)
    .bind(&hash)
    .bind(SESSION_DAYS as i32)
    .bind(device_hash)
    .fetch_one(&state.0.pool)
    .await?;
    Ok((token, expires.0.unix_timestamp()))
}

/// Guardián de los endpoints de administración. El token se compara por su
/// hash (evita fugas por temporización); no hay contraseña por defecto.
pub async fn require_admin(state: &AppState, headers: &HeaderMap) -> FunResult<()> {
    let expected = state.0.cfg.admin_token.as_ref().ok_or_else(|| {
        FunError::Unauthorized("administración no configurada en el servidor".to_string())
    })?;
    let provided = bearer(headers)?;
    if hash_secret(&state.0.cfg.secret_pepper, expected)
        != hash_secret(&state.0.cfg.secret_pepper, &provided)
    {
        return Err(FunError::Unauthorized(
            "token de administración no válido".to_string(),
        ));
    }
    Ok(())
}
