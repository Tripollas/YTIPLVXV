//! Punto de entrada del servidor FUN FUN v0.1.

use funfun_server::{config::Config, routes, state::AppState};
use sqlx::postgres::PgPoolOptions;
use std::net::SocketAddr;

#[tokio::main]
async fn main() {
    let cfg = Config::from_env();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "funfun_server=info,tower_http=info".into()),
        )
        .init();

    let pool = PgPoolOptions::new()
        .max_connections(cfg.max_db_connections)
        .connect(&cfg.database_url)
        .await
        .expect("no se pudo conectar a PostgreSQL");

    // Migraciones versionadas (database/migrations) aplicadas al arrancar.
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .expect("las migraciones fallaron");

    let state = AppState::new(pool, cfg.clone());

    // Carga en memoria la lista negra de redes y dispositivos (ip_bans y
    // device_bans) y el filtro de palabras: aplican desde el arranque.
    state.0.blacklist.load(&state.0.pool).await;
    state.0.words.load(&state.0.pool).await;

    // Difusión periódica del número de usuarios conectados (presencia en memoria).
    {
        let state = state.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(15));
            loop {
                interval.tick().await;
                let count = state.0.presence.count();
                let _ = state.0.presence_tx.send(count);
            }
        });
    }

    let app = routes::router(state);
    let addr: SocketAddr = cfg.bind.parse().expect("BIND_ADDR/PORT no válidos");
    tracing::info!("FUN FUN server v0.1 escuchando en http://{addr}");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("no se pudo enlazar el puerto");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("error del servidor");

    tracing::info!("servidor detenido de forma controlada");
}

/// Apagado controlado ante Ctrl+C (SIGINT) o SIGTERM (Render).
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("no se pudo instalar el manejador de Ctrl+C");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("no se pudo instalar el manejador de SIGTERM")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
