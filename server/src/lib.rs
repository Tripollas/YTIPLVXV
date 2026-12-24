//! FUN FUN v0.1 — servidor (Axum + SQLx + PostgreSQL + Protocol Buffers).
//!
//! El servidor es la única autoridad sobre el estado de la plataforma:
//! identidades anónimas, sesiones, publicaciones, comentarios, votos,
//! presencia, moderación y límites de spam se resuelven aquí.

pub mod abuse;
pub mod auth;
pub mod config;
pub mod error;
pub mod ipbans;
pub mod ipguard;
pub mod names;
pub mod panel;
pub mod pow;
pub mod proto {
    //! Tipos generados por prost desde `protocol/fun.proto`.
    include!(concat!(env!("OUT_DIR"), "/funfun.v1.rs"));
}
pub mod ratelimit;
pub mod routes;
pub mod state;
pub mod validation;
pub mod wordfilter;

// Re-exportados para las pruebas de integración.
pub use axum;
pub use hex;
pub use prost;
pub use sqlx;
pub use time;
pub use uuid;
