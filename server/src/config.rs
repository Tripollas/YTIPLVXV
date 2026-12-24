//! Configuración del servidor mediante variables de entorno.
//!
//! No hay valores por defecto para secretos: si falta `DATABASE_URL` o
//! `SECRET_PEPPER`, el servidor no arranca.

use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    pub bind: String,
    /// Token de administración (solo vive en el servidor). Si falta, los
    /// endpoints de administración quedan deshabilitados.
    pub admin_token: Option<String>,
    /// Pepper para hashear tokens de sesión y claves de recuperación.
    pub secret_pepper: String,
    pub post_max_chars: usize,
    pub comment_max_chars: usize,
    /// Máximo de publicaciones por identidad y hora.
    pub post_limit_per_hour: u32,
    /// Segundos mínimos entre dos publicaciones de la misma identidad (anti
    /// "una publicación por segundo"). 0 desactiva la ráfaga (solo tests).
    pub post_burst_seconds: u64,
    /// Máximo de comentarios por identidad y hora.
    pub comment_limit_per_hour: u32,
    /// Segundos mínimos entre dos comentarios de la misma identidad.
    pub comment_burst_seconds: u64,
    /// Máximo de votos por identidad y minuto.
    pub vote_limit_per_minute: u32,
    /// Máximo de identidades nuevas por IP y día.
    pub identity_limit_per_ip_per_day: u32,
    /// Máximo de lecturas (GET) por IP y minuto — capa global anti-hordas.
    pub read_limit_per_ip_per_minute: u32,
    /// Máximo de mutaciones (POST/PATCH/DELETE) por IP y minuto — la capa que
    /// frena a un atacante que fabrica identidades nuevas sin parar.
    pub mutate_limit_per_ip_per_minute: u32,
    /// Máximo de conexiones WebSocket nuevas por IP y minuto.
    pub ws_limit_per_ip_per_minute: u32,
    pub max_db_connections: u32,
}

impl Config {
    pub fn from_env() -> Config {
        let database_url =
            env::var("DATABASE_URL").expect("Falta DATABASE_URL (cadena de conexión a PostgreSQL)");
        let secret_pepper = env::var("SECRET_PEPPER")
            .expect("Falta SECRET_PEPPER (genera una con: openssl rand -hex 32)");

        // Render inyecta PORT; tiene prioridad sobre BIND_ADDR.
        let bind = match env::var("PORT") {
            Ok(port) => format!("0.0.0.0:{}", port.trim()),
            Err(_) => env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
        };
        let admin_token = env::var("ADMIN_TOKEN")
            .ok()
            .filter(|t| !t.trim().is_empty());

        Config {
            database_url,
            bind,
            admin_token,
            secret_pepper,
            post_max_chars: env_num("POST_MAX_CHARS", 2000),
            comment_max_chars: env_num("COMMENT_MAX_CHARS", 500),
            post_limit_per_hour: env_num("POST_LIMIT_PER_HOUR", 10),
            post_burst_seconds: env_num("POST_BURST_SECONDS", 30),
            comment_limit_per_hour: env_num("COMMENT_LIMIT_PER_HOUR", 40),
            comment_burst_seconds: env_num("COMMENT_BURST_SECONDS", 10),
            vote_limit_per_minute: env_num("VOTE_LIMIT_PER_MINUTE", 60),
            identity_limit_per_ip_per_day: env_num("IDENTITY_LIMIT_PER_IP_PER_DAY", 8),
            read_limit_per_ip_per_minute: env_num("READ_LIMIT_PER_IP_PER_MINUTE", 240),
            mutate_limit_per_ip_per_minute: env_num("MUTATE_LIMIT_PER_IP_PER_MINUTE", 120),
            ws_limit_per_ip_per_minute: env_num("WS_LIMIT_PER_IP_PER_MINUTE", 10),
            max_db_connections: env_num("MAX_DB_CONNECTIONS", 10),
        }
    }
}

fn env_num<T: std::str::FromStr>(key: &str, default: T) -> T {
    env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}
