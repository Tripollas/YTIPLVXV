//! Prueba de integración del panel (FUN GUARD R2): la página del panel debe
//! ofrecer el arranque del raíz SIN sesión previa. Sin raíz no existe ningún
//! admin que pueda iniciar sesión, así que el formulario vive en el login y
//! no dentro de la app (regresión del huevo de gallina).
//!
//! Archivo separado de api.rs: este binario de pruebas trae solo los
//! helpers mínimos que usa su test (los mismos de api.rs, sin cambios).

use funfun_server::axum;
use funfun_server::config::Config;
use funfun_server::routes;
use funfun_server::sqlx;
use funfun_server::state::AppState;
use std::net::SocketAddr;

static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn test_config(db: &str) -> Config {
    Config {
        database_url: db.to_string(),
        bind: "127.0.0.1:0".to_string(),
        admin_token: Some("test-admin-token".to_string()),
        secret_pepper: "test-pepper".to_string(),
        post_max_chars: 2000,
        comment_max_chars: 500,
        post_limit_per_hour: 3,
        post_burst_seconds: 0,
        comment_limit_per_hour: 40,
        comment_burst_seconds: 0,
        vote_limit_per_minute: 100,
        identity_limit_per_ip_per_day: 50,
        read_limit_per_ip_per_minute: 100_000,
        mutate_limit_per_ip_per_minute: 100_000,
        ws_limit_per_ip_per_minute: 100_000,
        pow_difficulty_bits: 0,
        pow_challenge_ttl_seconds: 300,
        duplicate_window_seconds: 1_800,
        velocity_posts_per_minute: 1_000_000,
        kill_posts: false,
        // Panel de administración (ruta secreta corta y fija para las pruebas).
        admin_panel_path: "panel-de-prueba-0123456789abcdef".to_string(),
        admin_session_hours: 4,
        max_db_connections: 5,
    }
}

const TABLES: &[&str] = &[
    "ip_bans",
    "device_bans",
    "admin_sessions",
    "announcements",
    "word_filter",
    "idempotency_keys",
    "votes",
    "comments",
    "reports",
    "user_blocks",
    "moderation_actions",
    "bans",
    "sessions",
    "posts",
    "users",
];

/// Levanta una instancia del servidor real en un puerto aleatorio, con las
/// tablas limpias para empezar desde estado determinista.
async fn spawn_app() -> (String, sqlx::PgPool) {
    let db = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL es requerida para las pruebas de integración");
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(5)
        .connect(&db)
        .await
        .expect("conectar a PostgreSQL");
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .expect("migraciones fallidas");

    for t in TABLES {
        sqlx::query(&format!("DELETE FROM {t}"))
            .execute(&pool)
            .await
            .expect("limpiar tablas");
    }

    let cfg = test_config(&db);
    let state = AppState::new(pool.clone(), cfg);
    let app = routes::router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    (format!("http://{addr}"), pool)
}

// ---------- helpers HTTP ----------

fn client() -> reqwest::Client {
    reqwest::Client::new()
}

/// URL base del panel para las pruebas (ruta secreta del config de test).
fn panel(base: &str) -> String {
    format!("{base}/panel-de-prueba-0123456789abcdef")
}

// ---------- prueba ----------

/// El formulario de arranque del raíz debe estar en la PANTALLA DE LOGIN:
/// sin raíz no existe ningún admin que pueda iniciar sesión, así que el
/// bootstrap tiene que ser alcanzable sin sesión previa (regresión del
/// huevo de gallina: antes vivía dentro de la app, invisible la primera vez).
#[tokio::test]
async fn panel_bootstrap_alcanzable_sin_sesion() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app().await;
    let resp = client().get(panel(&base)).send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let body = resp.text().await.unwrap();
    assert!(
        body.contains("¿Primera vez? Crear administrador raíz"),
        "el arranque del raíz se ofrece en el login, sin sesión"
    );
    assert!(
        body.contains("bootToken"),
        "el formulario pide el ADMIN_TOKEN del servidor"
    );
    assert!(
        body.contains("Clave de recuperación de tu identidad"),
        "el login pide la clave de recuperación, nunca el ADMIN_TOKEN"
    );
}
