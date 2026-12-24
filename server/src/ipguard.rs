//! Guardián per-IP: límite global de peticiones por dirección de red.
//!
//! Motivación: los límites por usuario no bastan cuando un atacante fabrica
//! identidades nuevas (el registro es anónimo por diseño). Esta capa limita
//! TODA mutación y toda lectura por IP, con o sin sesión.
//!
//! Modelo de confianza del proxy:
//! - Render (y otros proxies inversos) hablan con el servidor desde redes
//!   privadas; en ese caso la IP real del cliente llega en `X-Forwarded-For`.
//!   Se toma la entrada MÁS A LA DERECHA (la que añadió el proxy de confianza;
//!   cualquier IP falsa que el cliente haya puesto queda a su izquierda).
//! - Si la conexión llega desde una IP pública (sin proxy), la cabecera se
//!   ignora y se usa la IP del socket: nadie puede falsear su bucket.
//!
//! La IP solo vive en memoria (contador del limitador): nunca se registra en
//! la base de datos ni se expone en respuestas.

use crate::state::AppState;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// IP real del cliente a partir de la conexión y las cabeceras.
pub fn client_ip(headers: &HeaderMap, peer: SocketAddr) -> IpAddr {
    if is_trusted_proxy(peer.ip()) {
        // La entrada más a la derecha de X-Forwarded-For la añadió el proxy
        // de confianza: es la IP real vista por el servidor de borde.
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(ip) = xff
                .rsplit(',')
                .next()
                .and_then(|s| s.trim().parse::<IpAddr>().ok())
            {
                return ip;
            }
        }
    }
    peer.ip()
}

/// ¿La conexión viene del proxy interno (loopback, red privada o CGNAT 100.64/10)?
fn is_trusted_proxy(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4.is_loopback() || v4.is_private() || (u32::from(v4) >> 22) == 0x191
            // 100.64.0.0/10 (CGNAT de nubes)
        }
        IpAddr::V6(v6) => v6.is_loopback() || (v6.segments()[0] & 0xfe00) == 0xfc00,
    }
}

/// Middleware global de límites por IP. Se aplica a todo salvo /healthz:
/// lecturas (GET/HEAD) y mutaciones (POST/PATCH/DELETE) con cupos distintos.
pub async fn enforce(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    if req.uri().path() == "/healthz" {
        return next.run(req).await;
    }

    let ip = client_ip(req.headers(), peer);

    // Capa 0 — lista negra: redes (CIDR) y dispositivos baneados no pasan
    // aunque fabriquen identidades nuevas. Los dispositivos se comparan por
    // su hash (el id en claro nunca se almacena).
    let device = req
        .headers()
        .get("x-fun-device")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|d| crate::auth::hash_device(&state.0.cfg.secret_pepper, d));
    if state.0.blacklist.check(&ip, device.as_deref()) {
        let body = json!({
            "code": "banned",
            "message": "el acceso está bloqueado desde esta red o dispositivo"
        });
        return (StatusCode::FORBIDDEN, Json(body)).into_response();
    }

    let is_read = matches!(req.method().as_str(), "GET" | "HEAD");
    let (key, max) = if is_read {
        (
            format!("read:{ip}"),
            state.0.cfg.read_limit_per_ip_per_minute,
        )
    } else {
        (
            format!("mutate:{ip}"),
            state.0.cfg.mutate_limit_per_ip_per_minute,
        )
    };

    if !state.0.limiter.check(&key, max, Duration::from_secs(60)) {
        // Contador operativo para el panel (tasa de cortes 429).
        state
            .0
            .metrics
            .requests_429
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut retry = HeaderMap::new();
        retry.insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        let body = json!({
            "code": "rate_limited",
            "message": "demasiadas peticiones desde esta red; espera un momento"
        });
        return (StatusCode::TOO_MANY_REQUESTS, retry, Json(body)).into_response();
    }

    next.run(req).await
}
