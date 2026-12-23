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
    pub post_limit_per_hour: u32,
    pub comment_limit_per_hour: u32,
    pub vote_limit_per_minute: u32,
    pub identity_limit_per_ip_per_day: u32,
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
            Err(_) => env::var("BIND_ADDR")
                .unwrap_or_else(|_| "0.0.0.0:8080".to_string()),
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
            comment_limit_per_hour: env_num("COMMENT_LIMIT_PER_HOUR", 40),
            vote_limit_per_minute: env_num("VOTE_LIMIT_PER_MINUTE", 60),
            identity_limit_per_ip_per_day: env_num("IDENTITY_LIMIT_PER_IP_PER_DAY", 8),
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
