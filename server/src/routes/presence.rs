//! Presencia y tiempo real: contador real de usuarios conectados (ventana de
//! 120 s en memoria) vía HTTP y WebSocket con frames protobuf.

use crate::auth;
use crate::error::{FunError, FunResult};
use crate::ipguard::client_ip;
use crate::proto::{
    ws_client_frame, ws_server_frame, PresenceResponse, WsClientFrame, WsError, WsServerFrame,
};
use crate::routes::encode;
use crate::state::AppState;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::Response;
use futures_util::{SinkExt, StreamExt};
use prost::Message as _;
use std::net::SocketAddr;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;

/// GET /v1/presence — número real de usuarios conectados.
pub async fn count(State(state): State<AppState>) -> FunResult<Response> {
    Ok(encode(&PresenceResponse {
        online_users: state.0.presence.count(),
    }))
}

/// GET /v1/ws — canal de tiempo real. El PRIMER frame debe autenticar.
pub async fn ws(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> FunResult<Response> {
    // Límite de conexiones nuevas por red: sin esto, un bot abre miles de
    // sockets y agota el servidor (cada socket cuesta memoria y un timer).
    let ip = client_ip(&headers, addr);
    let per_min = state.0.cfg.ws_limit_per_ip_per_minute;
    if !state
        .0
        .limiter
        .check(&format!("wsconn:{ip}"), per_min, Duration::from_secs(60))
    {
        return Err(FunError::TooManyRequests(
            "demasiadas conexiones en tiempo real desde esta red".to_string(),
        ));
    }

    Ok(ws.on_upgrade(move |socket| handle_socket(socket, state)))
}

async fn handle_socket(socket: WebSocket, state: AppState) {
    let (mut sender, mut receiver) = socket.split();

    // Autenticación: primer frame binario en 10 s con el token de sesión.
    let user = match tokio::time::timeout(Duration::from_secs(10), receiver.next()).await {
        Ok(Some(Ok(Message::Binary(bytes)))) => match WsClientFrame::decode(bytes.as_ref()) {
            Ok(frame) => match frame.frame {
                Some(ws_client_frame::Frame::AuthToken(token)) => {
                    auth::authenticate_token(&state, &token).await.ok()
                }
                _ => None,
            },
            Err(_) => None,
        },
        _ => None,
    };

    let Some(user) = user else {
        let err = WsServerFrame {
            frame: Some(ws_server_frame::Frame::Error(WsError {
                code: 401,
                message: "autenticación requerida".into(),
            })),
        };
        let _ = sender.send(Message::Binary(err.encode_to_vec())).await;
        return;
    };

    state.0.presence.touch(user.id);
    let mut bcast = state.0.presence_tx.subscribe();

    // Conteo inicial inmediato.
    let hello = WsServerFrame {
        frame: Some(ws_server_frame::Frame::OnlineUsers(
            state.0.presence.count(),
        )),
    };
    let _ = sender.send(Message::Binary(hello.encode_to_vec())).await;

    loop {
        tokio::select! {
            item = receiver.next() => match item {
                Some(Ok(Message::Binary(bytes))) => {
                    if let Ok(frame) = WsClientFrame::decode(bytes.as_ref()) {
                        if let Some(ws_client_frame::Frame::Ping(true)) = frame.frame {
                            state.0.presence.touch(user.id);
                            let pong = WsServerFrame {
                                frame: Some(ws_server_frame::Frame::Pong(true)),
                            };
                            if sender.send(Message::Binary(pong.encode_to_vec())).await.is_err() {
                                break;
                            }
                        }
                    }
                }
                Some(Ok(Message::Ping(payload))) => {
                    let _ = sender.send(Message::Pong(payload)).await;
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {} // frames de texto ignorados
                Some(Err(_)) => break,
            },
            update = bcast.recv() => match update {
                Ok(count) => {
                    let frame = WsServerFrame {
                        frame: Some(ws_server_frame::Frame::OnlineUsers(count)),
                    };
                    if sender.send(Message::Binary(frame.encode_to_vec())).await.is_err() {
                        break;
                    }
                }
                Err(RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
        }
    }
}
