//! Prueba de integración del login del panel (FUN GUARD R3): el ÚNICO
//! credential del panel es el ADMIN_TOKEN del entorno. La clave de
//! recuperación fue retirada del login (un solo campo, sin bootstrap).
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

/// El panel pide SOLO el ADMIN_TOKEN (ni clave de recuperación ni
/// bootstrap), el ADMIN_TOKEN correcto abre sesión con rol raíz (creando
/// sola la identidad de servicio la primera vez) y la sesión sirve en
/// /api/me.
#[tokio::test]
async fn panel_login_solo_con_admin_token() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app().await;

    // 1. La página pide el ADMIN_TOKEN y ya no contiene el flujo retirado.
    let resp = client().get(panel(&base)).send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let body = resp.text().await.unwrap();
    assert!(
        body.contains("ADMIN_TOKEN"),
        "el login pide el ADMIN_TOKEN del servidor"
    );
    assert!(
        !body.contains("Clave de recuperación"),
        "la clave de recuperación desapareció del login"
    );
    assert!(
        !body.contains("bootToken"),
        "el formulario de primer arranque desapareció"
    );

    // 2. Una clave de recuperación (antes el credential) ya no abre el panel.
    let resp = client()
        .post(format!("{}/api/login", panel(&base)))
        .header("Content-Type", "application/json")
        .json(&serde_json::json!({"recovery_key": "aaaa-bbbb-cccc-dddd"}))
        .send()
        .await
        .unwrap();
    assert_eq!(
        resp.status().as_u16(),
        401,
        "una recovery key ya no sirve como credential"
    );

    // 3. El ADMIN_TOKEN correcto abre sesión y crea el raíz de servicio.
    let resp = client()
        .post(format!("{}/api/login", panel(&base)))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer test-admin-token")
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200, "el ADMIN_TOKEN abre sesión");
    let login: serde_json::Value = resp.json().await.unwrap();
    let token = login["token"].as_str().unwrap().to_string();
    assert_eq!(login["role"], "root");

    // 4. La sesión funciona contra /api/me.
    let resp = client()
        .get(format!("{}/api/me", panel(&base)))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let me: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(me["role"], "root");
}
