//! Estado compartido del servidor: pool de conexiones, configuración,
//! limitador de spam y presencia en memoria (sin persistir IPs ni presencia).

use crate::config::Config;
use crate::ratelimit::Limiter;
use sqlx::postgres::PgPool;
use std::collections::HashMap;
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
}

impl AppState {
    pub fn new(pool: PgPool, cfg: Config) -> AppState {
        let (presence_tx, _) = tokio::sync::broadcast::channel(256);
        AppState(Arc::new(AppInner {
            pool,
            cfg,
            limiter: Limiter::default(),
            presence: Presence::default(),
            presence_tx,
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
