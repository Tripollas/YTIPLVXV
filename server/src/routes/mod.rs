//! Definición del router HTTP + helpers de codificación protobuf.

pub mod admin;
pub mod comments;
pub mod identity;
pub mod posts;
pub mod presence;
pub mod social;
pub mod votes;

use crate::error::{FunError, FunResult};
use crate::state::AppState;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use prost::Message;
use serde_json::json;
use std::collections::HashMap;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/v1/identity", post(identity::create))
        .route("/v1/identity/restore", post(identity::restore))
        .route("/v1/identity/name", post(identity::set_name))
        .route("/v1/session/rotate", post(identity::rotate_session))
        .route("/v1/presence", get(presence::count))
        .route("/v1/ws", get(presence::ws))
        .route("/v1/pow/challenge", get(crate::pow::challenge))
        .route("/v1/posts", get(posts::list).post(posts::create))
        .route("/v1/posts/:id", patch(posts::edit).delete(posts::delete))
        .route(
            "/v1/posts/:id/comments",
            get(comments::list).post(comments::create),
        )
        .route("/v1/comments/:id", delete(comments::delete))
        .route("/v1/votes", post(votes::vote))
        .route("/v1/reports", post(social::report))
        .route("/v1/blocks", post(social::block).get(social::list_blocks))
        .route("/v1/blocks/:id", delete(social::unblock))
        .route("/v1/admin/reports", get(admin::list_reports))
        .route(
            "/v1/admin/reports/:id/status",
            post(admin::set_report_status),
        )
        .route("/v1/admin/content", post(admin::delete_content))
        .route("/v1/admin/bans", post(admin::ban))
        .route("/v1/admin/unbans", post(admin::unban))
        .route("/v1/admin/ipbans", post(admin::add_ip_ban))
        .route("/v1/admin/ipbans/:id", delete(admin::remove_ip_ban))
        .route("/v1/admin/devicebans", post(admin::add_device_ban))
        .route(
            "/v1/admin/devicebans/:hash",
            delete(admin::remove_device_ban),
        )
        .route("/v1/admin/killswitch", post(admin::set_kill_switch))
        // Panel de administración (FUN GUARD R2): montado en una URL secreta
        // y larga (ADMIN_PANEL_PATH) con su propio login y sesión corta.
        // `nest` solo cubre la variante exacta del prefijo, así que la URL
        // con slash final (".../") se sirve aparte: quien copie el enlace
        // con la barra incluida no debe recibir un 404.
        .nest(
            &format!("/{}", state.0.cfg.admin_panel_path),
            crate::panel::router(),
        )
        .route(
            &format!("/{}/", state.0.cfg.admin_panel_path),
            get(crate::panel::index),
        )
        .layer(middleware::from_fn(check_protocol_version))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            crate::ipguard::enforce,
        ))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(64 * 1024))
        .layer(tower_http::trace::TraceLayer::new_for_http())
        .with_state(state)
}

/// Versionado del protocolo: todo /v1/* exige `X-Fun-Protocol: 1`.
async fn check_protocol_version(req: axum::extract::Request, next: Next) -> Response {
    if req.uri().path().starts_with("/v1/") {
        let ok = req
            .headers()
            .get("x-fun-protocol")
            .and_then(|v| v.to_str().ok())
            == Some("1");
        if !ok {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "code": "bad_request",
                    "message": "cabecera X-Fun-Protocol requerida (versión 1)"
                })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

async fn health(State(state): State<AppState>) -> FunResult<&'static str> {
    sqlx::query("SELECT 1").execute(&state.0.pool).await?;
    Ok("ok")
}

// ---------- helpers de Protocol Buffers ----------

/// Decodifica el cuerpo como mensaje protobuf; cualquier error es una
/// petición malformada (nunca un panic).
pub async fn decode<T: Message + Default>(body: Bytes) -> FunResult<T> {
    T::decode(body.as_ref())
        .map_err(|_| FunError::BadRequest("mensaje protobuf malformado".to_string()))
}

/// Codifica una respuesta protobuf.
pub fn encode<T: Message>(msg: &T) -> Response {
    (
        [(header::CONTENT_TYPE, "application/x-protobuf")],
        msg.encode_to_vec(),
    )
        .into_response()
}

/// Extrae un parámetro de query opcional.
pub fn query_param(params: &HashMap<String, String>, key: &str) -> Option<String> {
    params
        .get(key)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}
