//! Capa anti-abuso: castigo progresivo, anti-duplicado y detector de velocidad.
//!
//! Motivación: tras el ataque de "publicaciones cada segundo", los límites
//! solos no bastan — reintentar el abuso no puede ser gratis. Esta capa:
//! - Escala el castigo con cada ofensa: aviso → enfriamiento → suspensión.
//! - Rechaza el mismo contenido pegado muchas veces (hash normalizado).
//! - Detecta velocidad sostenida (publicaciones por minuto) y alimenta la
//!   escalera de castigos.
//!
//! Todo vive en memoria (sin IPs, sin persistencia): al reiniciar, el castigo
//! activo en base de datos (bans) sigue aplicando vía auth::authenticate.

use crate::error::FunResult;
use crate::state::AppState;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use uuid::Uuid;

// ---------- castigo progresivo ----------

/// Peldaño alcanzado tras una ofensa más.
enum Ladder {
    /// Aviso: sin bloqueo adicional (el propio límite ya devolvió 429).
    Warn(u64),
    /// Enfriamiento en memoria durante N segundos.
    Cooldown(u64),
    /// Suspensión de 24 h en base de datos (revoca también las sesiones).
    BanDay,
    /// Suspensión permanente en base de datos.
    BanForever,
}

#[derive(Default)]
pub struct Punisher(Mutex<HashMap<Uuid, PunishState>>);

#[derive(Default)]
struct PunishState {
    strikes: u32,
    blocked_until: Option<Instant>,
    last_offense: Option<Instant>,
}

impl Punisher {
    /// Segundos de enfriamiento restantes para esta identidad, si los hay.
    pub fn blocked(&self, user: Uuid) -> Option<u64> {
        let mut map = self.0.lock().unwrap();
        let now = Instant::now();
        let st = map.get_mut(&user)?;
        match st.blocked_until {
            Some(t) if t > now => Some((t - now).as_secs().max(1)),
            _ => {
                st.blocked_until = None;
                None
            }
        }
    }

    /// Registra una ofensa y calcula el siguiente peldaño.
    fn hit(&self, user: Uuid) -> Ladder {
        let mut map = self.0.lock().unwrap();
        let now = Instant::now();
        let st = map.entry(user).or_default();
        st.strikes += 1;
        st.last_offense = Some(now);

        let (ladder, cooldown) = match st.strikes {
            1 => (Ladder::Warn(60), None),
            2 => (Ladder::Warn(120), None),
            3 => (Ladder::Cooldown(60), Some(60)),
            4 => (Ladder::Cooldown(900), Some(900)),
            5 => (Ladder::Cooldown(3_600), Some(3_600)),
            6 => (Ladder::BanDay, Some(86_400)),
            _ => (Ladder::BanForever, Some(86_400)),
        };
        if let Some(secs) = cooldown {
            st.blocked_until = Some(now + Duration::from_secs(secs));
        }

        // Limpieza: expulsa identidades sin bloqueo activo cuya última ofensa
        // es vieja (evita crecimiento infinito con identidades desechables).
        if map.len() > 16_384 {
            map.retain(|_, st| {
                st.blocked_until.is_some_and(|t| t > now)
                    || st
                        .last_offense
                        .is_some_and(|t| now - t < Duration::from_secs(3_600))
            });
        }
        ladder
    }
}

/// Devuelve el error correspondiente al castigo y aplica la escalera.
/// Los peldaños de suspensión escriben el ban en la base de datos con
/// cascada (sesiones, dispositivo y última IP conocida).
pub async fn penalize(state: &AppState, user: Uuid, what: &str) -> crate::error::FunError {
    match state.0.punisher.hit(user) {
        Ladder::Warn(secs) => crate::error::FunError::RateLimited(
            format!("vas demasiado rápido; espera un momento antes de {what} otra vez"),
            secs,
        ),
        Ladder::Cooldown(secs) => crate::error::FunError::RateLimited(
            format!("has abusado del límite: no puedes {what} durante {secs} segundos"),
            secs,
        ),
        Ladder::BanDay => {
            let _ = apply_ban(state, user, "abuso automatizado del límite", Some(86_400)).await;
            crate::error::FunError::Banned {
                reason: "abuso automatizado".to_string(),
                until: Some(time::OffsetDateTime::now_utc() + time::Duration::days(1)),
            }
        }
        Ladder::BanForever => {
            let _ = apply_ban(state, user, "abuso automatizado del límite", None).await;
            crate::error::FunError::Banned {
                reason: "abuso automatizado".to_string(),
                until: None,
            }
        }
    }
}

/// Comprueba que la identidad no esté cumpliendo un enfriamiento previo.
pub fn gate(state: &AppState, user: Uuid) -> FunResult<()> {
    if let Some(secs) = state.0.punisher.blocked(user) {
        return Err(crate::error::FunError::RateLimited(
            "estás en periodo de enfriamiento por abuso; espera un momento".to_string(),
            secs,
        ));
    }
    Ok(())
}

/// Suspensión en base de datos con ban en cascada: revoca TODAS las sesiones
/// y banea también el último dispositivo y la última IP conocidos.
pub async fn apply_ban(
    state: &AppState,
    user: Uuid,
    reason: &str,
    until_secs: Option<i64>,
) -> FunResult<()> {
    let until = until_secs.map(|s| time::OffsetDateTime::now_utc() + time::Duration::seconds(s));

    let mut tx = state.0.pool.begin().await?;
    sqlx::query("INSERT INTO bans (user_id, reason, banned_until) VALUES ($1, $2, $3)")
        .bind(user)
        .bind(reason)
        .bind(until)
        .execute(&mut *tx)
        .await?;
    // Revocación inmediata: sin sesiones, el token robado deja de servir.
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    // Cascada: último dispositivo e IP conocidos (migración 0004).
    let last: Option<(Option<String>, Option<String>)> =
        sqlx::query_as("SELECT last_device_hash, last_ip FROM users WHERE id = $1")
            .bind(user)
            .fetch_optional(&state.0.pool)
            .await?;
    if let Some((device, ip)) = last {
        if let Some(d) = device {
            let _ = sqlx::query(
                "INSERT INTO device_bans (device_hash, reason, expires_at) \
                 VALUES ($1, $2, $3) \
                 ON CONFLICT (device_hash) DO UPDATE SET reason = $2, expires_at = $3",
            )
            .bind(&d)
            .bind(reason)
            .bind(until)
            .execute(&state.0.pool)
            .await;
        }
        if let Some(ip) = ip {
            if let Ok(addr) = ip.parse::<std::net::IpAddr>() {
                // La cascada NUNCA bloquea loopback: si el proxy no manda
                // X-Forwarded-For todos los clientes comparten 127.0.0.1 y un
                // solo ban dejaría la plataforma entera fuera (y al propio
                // operador local). Un ban explícito por CIDR desde el panel
                // no tiene esta restricción.
                if !addr.is_loopback() {
                    let prefix = if addr.is_ipv4() { 32 } else { 128 };
                    let cidr = format!("{ip}/{prefix}");
                    let _ = sqlx::query(
                        "INSERT INTO ip_bans (cidr, reason, expires_at) VALUES ($1, $2, $3)",
                    )
                    .bind(&cidr)
                    .bind(reason)
                    .bind(until)
                    .execute(&state.0.pool)
                    .await;
                }
            }
        }
    }
    state.0.blacklist.load(&state.0.pool).await;
    Ok(())
}

// ---------- anti-duplicado ----------

#[derive(Default)]
pub struct DuplicateStore(Mutex<HashMap<Uuid, VecDeque<(u64, Instant)>>>);

impl DuplicateStore {
    /// `true` si el mismo contenido normalizado ya se publicó dentro de la
    /// ventana. Si es nuevo, lo registra.
    pub fn seen(&self, user: Uuid, content: &str, window_secs: u64) -> bool {
        let now = Instant::now();
        let window = Duration::from_secs(window_secs.max(1));
        let hash = content_hash(content);
        let mut map = self.0.lock().unwrap();
        let q = map.entry(user).or_default();
        while let Some((_, t)) = q.front() {
            if now.duration_since(*t) > window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.iter().any(|(h, _)| *h == hash) {
            return true;
        }
        q.push_back((hash, now));
        if map.len() > 8_192 {
            map.retain(|_, q| !q.is_empty());
        }
        false
    }
}

/// Huella del contenido: minúsculas y espacios colapsados. "Hola   MUNDO" y
/// "hola mundo" son el mismo spam pegado dos veces.
pub fn content_hash(content: &str) -> u64 {
    let mut norm = String::with_capacity(content.len());
    let mut prev_space = false;
    for c in content.chars() {
        if c.is_whitespace() {
            prev_space = true;
        } else {
            if prev_space && !norm.is_empty() {
                norm.push(' ');
            }
            prev_space = false;
            norm.extend(c.to_lowercase());
        }
    }
    let mut h = Sha256::new();
    h.update(norm.as_bytes());
    let out = h.finalize();
    let mut v = [0u8; 8];
    v.copy_from_slice(&out[..8]);
    u64::from_le_bytes(v)
}

// ---------- detector de velocidad ----------

#[derive(Default)]
pub struct Velocity(Mutex<HashMap<Uuid, VecDeque<Instant>>>);

impl Velocity {
    /// `true` si se supera el máximo sostenido en la ventana (60 s). El
    /// evento permitido se registra; el que supera el límite, no.
    pub fn over(&self, user: Uuid, max_per_window: u32, window_secs: u64) -> bool {
        let now = Instant::now();
        let window = Duration::from_secs(window_secs.max(1));
        let mut map = self.0.lock().unwrap();
        let q = map.entry(user).or_default();
        while let Some(front) = q.front() {
            if now.duration_since(*front) > window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= (max_per_window.max(1)) as usize {
            return true;
        }
        q.push_back(now);
        if map.len() > 8_192 {
            map.retain(|_, q| !q.is_empty());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_escalera_de_castigo_escala() {
        let p = Punisher::default();
        let u = Uuid::new_v4();
        assert!(matches!(p.hit(u), Ladder::Warn(_)));
        assert!(matches!(p.hit(u), Ladder::Warn(_)));
        assert!(matches!(p.hit(u), Ladder::Cooldown(60)));
        assert!(matches!(p.hit(u), Ladder::Cooldown(900)));
        assert!(matches!(p.hit(u), Ladder::Cooldown(3_600)));
        assert!(matches!(p.hit(u), Ladder::BanDay));
        assert!(matches!(p.hit(u), Ladder::BanForever));
        // Con 3 ofensas el bloqueo en memoria ya está activo.
        assert!(p.blocked(u).is_some());
    }

    #[test]
    fn identidades_distintas_no_se_contaminan() {
        let p = Punisher::default();
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        p.hit(a);
        assert!(p.blocked(b).is_none());
    }

    #[test]
    fn el_contenido_normalizado_colapsa_espacios_y_caso() {
        assert_eq!(content_hash("Hola   MUNDO"), content_hash("hola mundo"));
        assert_ne!(content_hash("hola"), content_hash("chau"));
    }
}
