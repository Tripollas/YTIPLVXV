//! Estado compartido del servidor: pool de conexiones, configuración,
//! limitador de spam y presencia en memoria (sin persistir IPs ni presencia).

use crate::config::Config;
use crate::ratelimit::Limiter;
use sqlx::postgres::PgPool;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone)]
pub struct AppState(pub Arc<AppInner>);

pub struct AppInner {
    pub pool: PgPool,
    pub cfg: Config,
    pub limiter: Limiter,
    pub presence: Presence,
    /// Canal para difundir el número de usuarios conectados a los WebSockets.
    pub presence_tx: tokio::sync::broadcast::Sender<i32>,
    /// Castigo progresivo por abuso (escalera de suspensiones).
    pub punisher: crate::abuse::Punisher,
    /// Anti-duplicado de contenido por identidad.
    pub dupes: crate::abuse::DuplicateStore,
    /// Detector de velocidad sostenida (publicaciones por minuto).
    pub velocity: crate::abuse::Velocity,
    /// Desafíos PoW en curso (anti-spam de publicaciones).
    pub pow: crate::pow::PowStore,
    /// Bans de red (CIDR) y de dispositivo, cacheados en memoria.
    pub blacklist: crate::ipbans::Blacklist,
    /// Filtro de palabras del panel (en memoria).
    pub words: crate::wordfilter::WordFilter,
    /// Contadores operativos para el panel (429, arranque).
    pub metrics: Metrics,
    /// Interruptor de emergencia: pausa publicaciones y comentarios.
    pub kill: AtomicBool,
}

/// Contadores operativos del servidor (para el panel de administración).
pub struct Metrics {
    /// Peticiones cortadas por los límites per-IP desde el arranque.
    pub requests_429: std::sync::atomic::AtomicU64,
    /// Unix del arranque, para contextualizar los contadores.
    pub started_unix: i64,
}

impl AppState {
    pub fn new(pool: PgPool, cfg: Config) -> AppState {
        let (presence_tx, _) = tokio::sync::broadcast::channel(256);
        let kill = AtomicBool::new(cfg.kill_posts);
        AppState(Arc::new(AppInner {
            pool,
            cfg,
            limiter: Limiter::default(),
            presence: Presence::default(),
            presence_tx,
            punisher: crate::abuse::Punisher::default(),
            dupes: crate::abuse::DuplicateStore::default(),
            velocity: crate::abuse::Velocity::default(),
            pow: crate::pow::PowStore::default(),
            blacklist: crate::ipbans::Blacklist::default(),
            words: crate::wordfilter::WordFilter::default(),
            metrics: Metrics {
                requests_429: std::sync::atomic::AtomicU64::new(0),
                started_unix: time::OffsetDateTime::now_utc().unix_timestamp(),
            },
            kill,
        }))
    }
}

/// Presencia en memoria: usuarios vistos en los últimos 120 s.
/// No se persiste y no contiene información sensible (solo el UUID interno).
#[derive(Default)]
pub struct Presence(Mutex<HashMap<Uuid, Instant>>);

impl Presence {
    const WINDOW: Duration = Duration::from_secs(120);

    pub fn touch(&self, user: Uuid) {
        self.0.lock().unwrap().insert(user, Instant::now());
    }

    pub fn count(&self) -> i32 {
        let mut map = self.0.lock().unwrap();
        let now = Instant::now();
        map.retain(|_, seen| now.duration_since(*seen) < Self::WINDOW);
        map.len() as i32
    }
}
