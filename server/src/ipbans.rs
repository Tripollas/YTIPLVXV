//! Lista negra de redes (CIDR) y de dispositivos, con expiración.
//!
//! Vive en memoria para no tocar la base de datos en cada petición y se
//! recarga desde `ip_bans`/`device_bans` (migración 0004) al arrancar y tras
//! cada cambio administrativo. Los bans caducan solos.
//!
//! Soporta CIDR IPv4 completo ("203.0.113.0/24"); para IPv6 se compara la
//! dirección exacta (los clientes de Render llegan por IPv4 mayoritariamente
//! y los ataques automatizados usan prefijos IPv4).
//!
//! Los dispositivos se guardan SIEMPRE como SHA-256(pepper, device_id): el
//! id en claro nunca llega a la base de datos ni a esta lista.

use sqlx::postgres::PgPool;
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use time::OffsetDateTime;

#[derive(Default)]
pub struct Blacklist(Mutex<Inner>);

#[derive(Default)]
struct Inner {
    /// (red, máscara, expiración) por CIDR IPv4.
    v4: Vec<(u32, u32, Option<Instant>)>,
    /// Coincidencia exacta de IPv6 (u128) con su expiración.
    v6: HashMap<u128, Option<Instant>>,
    /// Bans por dispositivo (hash hex SHA-256) con su expiración.
    devices: HashMap<String, Option<Instant>>,
}

/// Convierte la expiración de la BD (OffsetDateTime) en Instant de memoria.
/// `None` = permanente.
fn expiry_instant(expires_at: Option<OffsetDateTime>) -> Option<Instant> {
    let Some(e) = expires_at else {
        return None;
    };
    let secs = e.unix_timestamp() - OffsetDateTime::now_utc().unix_timestamp();
    if secs <= 0 {
        return Some(Instant::now()); // ya venció
    }
    Some(Instant::now() + Duration::from_secs(secs as u64))
}

/// `true` si la entrada sigue vigente (None = permanente).
fn not_expired(t: Option<Instant>) -> bool {
    t.is_none_or(|t| Instant::now() < t)
}

impl Blacklist {
    /// Carga (o recarga) las listas activas desde la base de datos.
    ///
    /// Importante para axum: las consultas a la BD se hacen ANTES de tomar el
    /// candado (MutexGuard no es Send; sostenerlo a través de un `await`
    /// rompería el trait Handler de todo handler que llame aquí).
    pub async fn load(&self, pool: &PgPool) {
        let ip_rows: Vec<(String, Option<OffsetDateTime>)> = sqlx::query_as(
            "SELECT cidr, expires_at FROM ip_bans \
             WHERE active AND (expires_at IS NULL OR expires_at > now())",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let device_rows: Vec<(String, Option<OffsetDateTime>)> = sqlx::query_as(
            "SELECT device_hash, expires_at FROM device_bans \
             WHERE expires_at IS NULL OR expires_at > now()",
        )
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let mut inner = self.0.lock().unwrap();
        inner.v4.clear();
        inner.v6.clear();
        inner.devices.clear();
        for (cidr, exp) in ip_rows {
            let until = expiry_instant(exp);
            if let Some((net, mask)) = parse_cidr_v4(&cidr) {
                inner.v4.push((net, mask, until));
            } else if let Some(addr) = parse_v6_exact(&cidr) {
                inner.v6.insert(addr, until);
            }
        }
        for (hash, exp) in device_rows {
            inner.devices.insert(hash, expiry_instant(exp));
        }
    }

    /// `true` si la IP o el dispositivo están bloqueados. Purga las entradas
    /// vencidas al consultarse.
    pub fn check(&self, ip: &std::net::IpAddr, device_hash: Option<&str>) -> bool {
        let mut inner = self.0.lock().unwrap();
        inner.v4.retain(|(_, _, t)| not_expired(*t));
        inner.v6.retain(|_, t| not_expired(*t));
        inner.devices.retain(|_, t| not_expired(*t));

        let ip_banned = match ip {
            std::net::IpAddr::V4(v4) => {
                let raw = u32::from(*v4);
                inner.v4.iter().any(|(net, mask, _)| raw & mask == *net)
            }
            std::net::IpAddr::V6(v6) => inner.v6.contains_key(&u128::from(*v6)),
        };
        if ip_banned {
            return true;
        }
        device_hash.is_some_and(|d| inner.devices.contains_key(d))
    }

    /// Valida una notación CIDR (para los endpoints de administración).
    pub fn valid_cidr(cidr: &str) -> bool {
        parse_cidr_v4(cidr).is_some() || parse_v6_exact(cidr).is_some()
    }
}

/// Analiza "a.b.c.d/prefijo" (IPv4 con CIDR). Máscara derivada del prefijo.
fn parse_cidr_v4(s: &str) -> Option<(u32, u32)> {
    let (addr, prefix) = s.split_once('/')?;
    let addr: Ipv4Addr = addr.trim().parse().ok()?;
    let prefix: u32 = prefix.trim().parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    Some((u32::from(addr) & mask, mask))
}

/// IPv6 solo como dirección exacta (con o sin "/128").
fn parse_v6_exact(s: &str) -> Option<u128> {
    let addr = s.split_once('/').map_or(s, |(a, _)| a);
    let addr: Ipv6Addr = addr.trim().parse().ok()?;
    Some(u128::from(addr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn los_cidrs_ipv4_se_parsean_y_aplican() {
        let (net, mask) = parse_cidr_v4("203.0.113.0/24").unwrap();
        let inside = u32::from(Ipv4Addr::new(203, 0, 113, 77));
        let outside = u32::from(Ipv4Addr::new(203, 0, 114, 1));
        assert!(inside & mask == net);
        assert!(outside & mask != net);
        assert!(parse_cidr_v4("1.2.3.4/33").is_none());
        assert!(parse_cidr_v4("no-es-ip/8").is_none());
        // /32 = host completo, /0 = todo.
        let (_, mask32) = parse_cidr_v4("9.9.9.9/32").unwrap();
        assert_eq!(mask32, u32::MAX);
        let (net0, mask0) = parse_cidr_v4("9.9.9.9/0").unwrap();
        assert_eq!((net0, mask0), (0, 0));
    }

    #[test]
    fn la_ipv6_solo_coincide_exacta() {
        assert!(parse_v6_exact("2001:db8::1").is_some());
        assert!(parse_v6_exact("2001:db8::1/128").is_some());
        assert!(parse_v6_exact("no-es-ipv6").is_none());
    }
}
