//! Pruebas de integración de FUN FUN v0.1.
//!
//! Requieren PostgreSQL real vía DATABASE_URL (en CI se usa el servicio
//! postgres:16). Verifican: identidades, sesiones, publicaciones, votos
//! (incluida concurrencia), comentarios, permisos, límites de spam,
//! reportes, bloqueos, idempotencia, restauración y administración.

use funfun_server::axum;
use funfun_server::config::Config;
use funfun_server::prost::Message;
use funfun_server::proto::*;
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
        post_limit_per_hour: 3, // reducido a propósito para probar el límite de spam
        post_burst_seconds: 0,  // desactivado por defecto para no romper las pruebas por tiempo
        comment_limit_per_hour: 40,
        comment_burst_seconds: 0,
        vote_limit_per_minute: 100,
        identity_limit_per_ip_per_day: 50,
        read_limit_per_ip_per_minute: 100_000,
        mutate_limit_per_ip_per_minute: 100_000,
        ws_limit_per_ip_per_minute: 100_000,
        // Capas anti-abuso: desactivadas por defecto en pruebas (cada prueba
        // de seguridad ajusta su valor concreto).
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

/// Levanta una instancia del servidor real en un puerto aleatorio.
/// `clean` borra todas las tablas antes de empezar (estado determinista).
/// `tweak` ajusta la configuración (límites) para la prueba concreta.
async fn spawn_app_with(clean: bool, tweak: impl FnOnce(&mut Config)) -> (String, sqlx::PgPool) {
    let db = std::env::var("DATABASE_URL")
        .expect("DATABASE_URL es requerida para las pruebas de integración");
    let mut cfg = test_config(&db);
    tweak(&mut cfg);
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(cfg.max_db_connections)
        .connect(&db)
        .await
        .expect("conectar a PostgreSQL");
    sqlx::migrate!("../database/migrations")
        .run(&pool)
        .await
        .expect("migraciones fallidas");

    if clean {
        for t in TABLES {
            sqlx::query(&format!("DELETE FROM {t}"))
                .execute(&pool)
                .await
                .expect("limpiar tablas");
        }
    }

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

async fn spawn_app(clean: bool) -> (String, sqlx::PgPool) {
    spawn_app_with(clean, |_| {}).await
}

// ---------- helpers HTTP ----------

fn client() -> reqwest::Client {
    reqwest::Client::new()
}

async fn pb<T: Message + Default>(resp: reqwest::Response) -> T {
    let status = resp.status();
    let bytes = resp.bytes().await.expect("leer cuerpo de respuesta");
    T::decode(bytes.as_ref())
        .unwrap_or_else(|_| panic!("respuesta protobuf malformada (HTTP {status})"))
}

async fn create_identity(base: &str) -> IdentityResponse {
    let resp = client()
        .post(format!("{base}/v1/identity"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .body(CreateIdentityRequest::default().encode_to_vec())
        .send()
        .await
        .expect("petición de identidad");
    assert_eq!(
        resp.status().as_u16(),
        200,
        "crear identidad: {}",
        resp.status()
    );
    pb::<IdentityResponse>(resp).await
}

async fn post_pb<T: Message + Default, R: Message + Default>(
    base: &str,
    path: &str,
    msg: &T,
    token: Option<&str>,
) -> R {
    let mut req = client()
        .post(format!("{base}{path}"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .body(msg.encode_to_vec());
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    let resp = req.send().await.expect("petición fallida");
    pb::<R>(resp).await
}

async fn get_resp(base: &str, path: &str, token: Option<&str>) -> reqwest::Response {
    let mut req = client()
        .get(format!("{base}{path}"))
        .header("X-Fun-Protocol", "1");
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    req.send().await.expect("petición GET fallida")
}

async fn expect_error(resp: reqwest::Response, status: u16, code: &str) {
    let got = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    let json: serde_json::Value = serde_json::from_str(&body)
        .unwrap_or_else(|e| panic!("el error debería ser JSON (HTTP {got}): {body:?} ({e})"));
    assert_eq!(
        json["code"].as_str().unwrap_or_default(),
        code,
        "código de error inesperado (HTTP {got}): {json}"
    );
    assert_eq!(got, status, "HTTP inesperado para {code}");
}

// ---------- pruebas ----------

#[tokio::test]
async fn healthz_funciona() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let resp = client()
        .get(format!("{base}/healthz"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    assert_eq!(resp.text().await.unwrap(), "ok");
}

#[tokio::test]
async fn creacion_de_identidades_anonimas_unicas() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let b = create_identity(&base).await;

    assert!(a
        .user
        .as_ref()
        .unwrap()
        .display_name
        .starts_with("Anónimo-"));
    assert!(b
        .user
        .as_ref()
        .unwrap()
        .display_name
        .starts_with("Anónimo-"));
    assert_ne!(a.user.as_ref().unwrap().id, b.user.as_ref().unwrap().id);
    assert_ne!(a.session_token, b.session_token);
    assert_eq!(a.recovery_key.len(), 19); // xxxx-xxxx-xxxx-xxxx
    assert!(!a.session_token.is_empty());
}

#[tokio::test]
async fn sesion_persistente_entre_peticiones() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let id = create_identity(&base).await;
    let token = id.session_token.clone();

    for _ in 0..3 {
        let resp = get_resp(&base, "/v1/posts?limit=5", Some(&token)).await;
        assert_eq!(resp.status().as_u16(), 200, "la sesión debe seguir válida");
        pb::<ListPostsResponse>(resp).await;
    }
}

#[tokio::test]
async fn crear_publicacion_y_persistir_tras_reinicio() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let id = create_identity(&base).await;

    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "¿Y si hacemos que FUN FUN sea el rincón más extraño de internet?".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&id.session_token),
    )
    .await;
    assert_eq!(post.author_name, id.user.as_ref().unwrap().display_name);

    // "Reinicio": nueva instancia del servidor sobre la misma base de datos.
    let (base2, _pool2) = spawn_app(false).await;
    let resp = get_resp(&base2, "/v1/posts?limit=10", Some(&id.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    assert!(
        feed.posts
            .iter()
            .any(|p| p.id == post.id && p.content == post.content),
        "la publicación debe persistir tras reiniciar el servidor"
    );
}

#[tokio::test]
async fn votar_cambiar_y_retirar_voto() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "voto de prueba".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&a.session_token),
    )
    .await;

    // Voto positivo.
    let p: Post = post_pb(
        &base,
        "/v1/votes",
        &VoteRequest {
            post_id: post.id.clone(),
            value: 1,
        },
        Some(&a.session_token),
    )
    .await;
    assert_eq!((p.upvotes, p.downvotes, p.my_vote), (1, 0, 1));

    // Voto duplicado (mismo valor): idempotente.
    let p: Post = post_pb(
        &base,
        "/v1/votes",
        &VoteRequest {
            post_id: post.id.clone(),
            value: 1,
        },
        Some(&a.session_token),
    )
    .await;
    assert_eq!((p.upvotes, p.my_vote), (1, 1));

    // Cambio a negativo.
    let p: Post = post_pb(
        &base,
        "/v1/votes",
        &VoteRequest {
            post_id: post.id.clone(),
            value: -1,
        },
        Some(&a.session_token),
    )
    .await;
    assert_eq!((p.upvotes, p.downvotes, p.my_vote), (0, 1, -1));

    // Retirada.
    let p: Post = post_pb(
        &base,
        "/v1/votes",
        &VoteRequest {
            post_id: post.id.clone(),
            value: 0,
        },
        Some(&a.session_token),
    )
    .await;
    assert_eq!((p.upvotes, p.downvotes, p.my_vote), (0, 0, 0));
}

#[tokio::test]
async fn votos_concurrentes_del_mismo_usuario_no_duplican() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "carrera de votos".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&a.session_token),
    )
    .await;

    // 12 peticiones simultáneas del mismo usuario con el mismo voto.
    let mut handles = Vec::new();
    for _ in 0..12 {
        let base = base.clone();
        let token = a.session_token.clone();
        let pid = post.id.clone();
        handles.push(tokio::spawn(async move {
            client()
                .post(format!("{base}/v1/votes"))
                .header("X-Fun-Protocol", "1")
                .header("Content-Type", "application/x-protobuf")
                .header("Authorization", format!("Bearer {token}"))
                .body(
                    VoteRequest {
                        post_id: pid,
                        value: 1,
                    }
                    .encode_to_vec(),
                )
                .send()
                .await
                .expect("petición de voto concurrente")
                .status()
                .as_u16()
        }));
    }
    for h in handles {
        assert_eq!(h.await.unwrap(), 200);
    }

    let resp = get_resp(&base, "/v1/posts?limit=5", Some(&a.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    let p = feed.posts.iter().find(|p| p.id == post.id).unwrap();
    assert_eq!(
        p.upvotes, 1,
        "la restricción única debe impedir votos duplicados concurrentes"
    );
    assert_eq!(p.my_vote, 1);
}

#[tokio::test]
async fn votos_concurrentes_de_usuarios_distintos_suman() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let author = create_identity(&base).await;
    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "sumando votos".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&author.session_token),
    )
    .await;

    let mut voters = Vec::new();
    for _ in 0..5 {
        voters.push(create_identity(&base).await);
    }
    let mut results = Vec::new();
    for voter in &voters {
        let resp = client()
            .post(format!("{base}/v1/votes"))
            .header("X-Fun-Protocol", "1")
            .header("Content-Type", "application/x-protobuf")
            .header("Authorization", format!("Bearer {}", voter.session_token))
            .body(
                VoteRequest {
                    post_id: post.id.clone(),
                    value: 1,
                }
                .encode_to_vec(),
            )
            .send()
            .await
            .unwrap();
        results.push(resp.status().as_u16());
    }
    assert!(
        results.iter().all(|s| *s == 200),
        "todos los votos deben ser 200: {results:?}"
    );

    let resp = get_resp(&base, "/v1/posts?limit=5", Some(&author.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    let p = feed.posts.iter().find(|p| p.id == post.id).unwrap();
    assert_eq!(p.upvotes, 5);
}

#[tokio::test]
async fn comentarios_respuestas_y_permisos() {
    let _g = TEST_LOCK.lock().await;
    // El borrado fallido debe distinguir 403 de 404 sin pedir otra conexión.
    let (base, _pool) = spawn_app_with(true, |cfg| cfg.max_db_connections = 1).await;
    let a = create_identity(&base).await;
    let b = create_identity(&base).await;

    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "post con comentarios".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&a.session_token),
    )
    .await;

    let root: Comment = post_pb(
        &base,
        &format!("/v1/posts/{}/comments", post.id),
        &CreateCommentRequest {
            post_id: post.id.clone(),
            parent_id: String::new(),
            content: "primer comentario".into(),
            idempotency_key: String::new(),
        },
        Some(&b.session_token),
    )
    .await;

    // Respuesta a un comentario raíz.
    let reply: Comment = post_pb(
        &base,
        &format!("/v1/posts/{}/comments", post.id),
        &CreateCommentRequest {
            post_id: post.id.clone(),
            parent_id: root.id.clone(),
            content: "respuesta al primero".into(),
            idempotency_key: String::new(),
        },
        Some(&a.session_token),
    )
    .await;
    assert_eq!(reply.parent_id, root.id);

    // Responder a una respuesta → 400 (profundidad máxima 1).
    let resp = client()
        .post(format!("{base}/v1/posts/{}/comments", post.id))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", b.session_token))
        .body(
            CreateCommentRequest {
                post_id: post.id.clone(),
                parent_id: reply.id.clone(),
                content: "no permitido".into(),
                idempotency_key: String::new(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "bad_request").await;

    // Cada página contiene un comentario, incluida la última.
    let path = format!("/v1/posts/{}/comments?limit=1", post.id);
    let first: ListCommentsResponse =
        pb(get_resp(&base, &path, Some(&a.session_token)).await).await;
    assert_eq!(first.comments.len(), 1);
    assert_eq!(first.comments[0].id, root.id);
    assert!(first.has_more);

    let next = format!("{path}&cursor={}", first.next_cursor);
    let last: ListCommentsResponse = pb(get_resp(&base, &next, Some(&a.session_token)).await).await;
    assert_eq!(last.comments.len(), 1);
    assert_eq!(last.comments[0].id, reply.id);
    assert!(!last.has_more);

    let delete_reply = |token: &str| {
        client()
            .delete(format!("{base}/v1/comments/{}", reply.id))
            .header("X-Fun-Protocol", "1")
            .header("Authorization", format!("Bearer {token}"))
            .timeout(std::time::Duration::from_secs(5))
            .send()
    };

    let resp = delete_reply(&b.session_token).await.unwrap();
    expect_error(resp, 403, "forbidden").await;

    // Solo el primer borrado del autor debe reducir el contador.
    let resp = delete_reply(&a.session_token).await.unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let resp = delete_reply(&a.session_token).await.unwrap();
    expect_error(resp, 404, "not_found").await;

    let resp = get_resp(&base, "/v1/posts?limit=5", Some(&a.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    let p = feed.posts.iter().find(|p| p.id == post.id).unwrap();
    assert_eq!(p.comment_count, 1);
}

#[tokio::test]
async fn rechaza_sesiones_invalidas() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let resp = get_resp(&base, "/v1/posts", Some("deadbeefdeadbeefdeadbeefdeadbeef")).await;
    expect_error(resp, 401, "unauthorized").await;
}

#[tokio::test]
async fn limita_spam_de_publicaciones() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let id = create_identity(&base).await;

    for i in 0..3 {
        let resp = client()
            .post(format!("{base}/v1/posts"))
            .header("X-Fun-Protocol", "1")
            .header("Content-Type", "application/x-protobuf")
            .header("Authorization", format!("Bearer {}", id.session_token))
            .body(
                CreatePostRequest {
                    content: format!("spam {i}"),
                    idempotency_key: String::new(),
                    ..Default::default()
                }
                .encode_to_vec(),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 200, "las 3 primeras deben pasar");
    }
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "spam 4".into(),
                idempotency_key: String::new(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 429, "rate_limited").await;
}

#[tokio::test]
async fn reportes_funcionan() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let b = create_identity(&base).await;

    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "contenido reportable".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&a.session_token),
    )
    .await;

    let resp = client()
        .post(format!("{base}/v1/reports"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", b.session_token))
        .body(
            ReportRequest {
                target_type: TargetType::Post as i32,
                target_id: post.id.clone(),
                reason: 1, // spam
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // Duplicado del mismo usuario → éxito idempotente.
    let resp = client()
        .post(format!("{base}/v1/reports"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", b.session_token))
        .body(
            ReportRequest {
                target_type: TargetType::Post as i32,
                target_id: post.id.clone(),
                reason: 2,
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // El admin ve el reporte.
    let resp = client()
        .get(format!("{base}/v1/admin/reports?status=open"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", "Bearer test-admin-token")
        .send()
        .await
        .unwrap();
    let reports: ListReportsResponse = pb(resp).await;
    assert_eq!(reports.reports.len(), 1);
    assert_eq!(reports.reports[0].target_id, post.id);
}

#[tokio::test]
async fn bloqueos_ocultan_contenido_y_impiden_interaccion() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let b = create_identity(&base).await;

    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "post de b".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&b.session_token),
    )
    .await;

    // A bloquea a B.
    post_pb::<BlockRequest, Empty>(
        &base,
        "/v1/blocks",
        &BlockRequest {
            user_id: b.user.as_ref().unwrap().id.clone(),
        },
        Some(&a.session_token),
    )
    .await;

    // El feed de A ya no muestra el post de B.
    let resp = get_resp(&base, "/v1/posts?limit=50", Some(&a.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    assert!(
        !feed.posts.iter().any(|p| p.id == post.id),
        "el post bloqueado no debe aparecer"
    );

    // A no puede votar el post de B → 403.
    let resp = client()
        .post(format!("{base}/v1/votes"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .body(
            VoteRequest {
                post_id: post.id.clone(),
                value: 1,
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 403, "forbidden").await;

    // Lista de bloqueados.
    let resp = get_resp(&base, "/v1/blocks", Some(&a.session_token)).await;
    let blocks: ListBlocksResponse = pb(resp).await;
    assert_eq!(blocks.users.len(), 1);

    // Desbloquear → el post vuelve.
    let bid = b.user.as_ref().unwrap().id.clone();
    let resp = client()
        .delete(format!("{base}/v1/blocks/{bid}"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    let resp = get_resp(&base, "/v1/posts?limit=50", Some(&a.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    assert!(feed.posts.iter().any(|p| p.id == post.id));
}

#[tokio::test]
async fn idempotencia_evita_publicaciones_duplicadas() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;

    let msg = CreatePostRequest {
        content: "reintento de red".into(),
        idempotency_key: "clave-1".into(),
        ..Default::default()
    };
    let p1: Post = post_pb(&base, "/v1/posts", &msg, Some(&a.session_token)).await;
    let p2: Post = post_pb(&base, "/v1/posts", &msg, Some(&a.session_token)).await;
    assert_eq!(
        p1.id, p2.id,
        "el reintento con la misma clave debe devolver el mismo post"
    );

    let resp = get_resp(&base, "/v1/posts?limit=50", Some(&a.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    assert_eq!(feed.posts.len(), 1);
}

#[tokio::test]
async fn rechaza_contenido_y_nombres_no_validos() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;

    // Publicación demasiado larga (2001 caracteres).
    let long = "x".repeat(2001);
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .body(
            CreatePostRequest {
                content: long,
                idempotency_key: String::new(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "bad_request").await;

    // Nombre demasiado corto.
    let resp = client()
        .post(format!("{base}/v1/identity/name"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .body(
            UpdateNameRequest {
                display_name: "Ab".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "bad_request").await;

    // Nombre ofensivo/reservado.
    let resp = client()
        .post(format!("{base}/v1/identity/name"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .body(
            UpdateNameRequest {
                display_name: "SoyAdmin".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "bad_request").await;

    // Nombre que imita identidades generadas.
    let resp = client()
        .post(format!("{base}/v1/identity/name"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .body(
            UpdateNameRequest {
                display_name: "Anónimo-Falso-99".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "bad_request").await;

    // Nombre personalizado válido y único.
    let resp = client()
        .post(format!("{base}/v1/identity/name"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .body(
            UpdateNameRequest {
                display_name: "Tripollas Real".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // Otro usuario no puede apropiarse del mismo nombre → 409.
    let b = create_identity(&base).await;
    let resp = client()
        .post(format!("{base}/v1/identity/name"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", b.session_token))
        .body(
            UpdateNameRequest {
                display_name: "tripollas real".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 409, "conflict").await;
}

#[tokio::test]
async fn restauracion_de_identidad_revoca_sesiones_previas() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let old_token = a.session_token.clone();

    let restored: IdentityResponse = post_pb(
        &base,
        "/v1/identity/restore",
        &RestoreIdentityRequest {
            recovery_key: a.recovery_key.clone(),
        },
        None,
    )
    .await;
    assert_eq!(
        restored.user.as_ref().unwrap().id,
        a.user.as_ref().unwrap().id,
        "la identidad restaurada debe ser la misma"
    );

    // La sesión anterior queda revocada.
    let resp = get_resp(&base, "/v1/posts", Some(&old_token)).await;
    expect_error(resp, 401, "unauthorized").await;

    // La nueva sesión funciona.
    let resp = get_resp(&base, "/v1/posts", Some(&restored.session_token)).await;
    assert_eq!(resp.status().as_u16(), 200);

    // Clave incorrecta → 404.
    let resp = client()
        .post(format!("{base}/v1/identity/restore"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .body(
            RestoreIdentityRequest {
                recovery_key: "0000-0000-0000-0000".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 404, "not_found").await;
}

#[tokio::test]
async fn administracion_elimina_y_suspende() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let b = create_identity(&base).await;

    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "para moderar".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&a.session_token),
    )
    .await;

    // Sin token admin → rechazado.
    let resp = client()
        .get(format!("{base}/v1/admin/reports"))
        .header("X-Fun-Protocol", "1")
        .send()
        .await
        .unwrap();
    expect_error(resp, 401, "unauthorized").await;

    // El admin elimina el post de A.
    let resp = client()
        .post(format!("{base}/v1/admin/content"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", "Bearer test-admin-token")
        .body(
            AdminDeleteRequest {
                target_type: TargetType::Post as i32,
                target_id: post.id.clone(),
                reason: "prueba de moderación".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    let resp = get_resp(&base, "/v1/posts?limit=50", Some(&b.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    assert!(
        !feed.posts.iter().any(|p| p.id == post.id),
        "el post moderado no debe aparecer"
    );

    // El admin suspende a B (permanente): la revocación de sesiones es
    // INMEDIATA (FUN SECURE R2), así que su token deja de servir → 401.
    let resp = client()
        .post(format!("{base}/v1/admin/bans"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", "Bearer test-admin-token")
        .body(
            AdminBanRequest {
                user_id: b.user.as_ref().unwrap().id.clone(),
                reason: "prueba".into(),
                until_unix: 0,
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    let resp = get_resp(&base, "/v1/posts", Some(&b.session_token)).await;
    expect_error(resp, 401, "unauthorized").await;
}

#[tokio::test]
async fn paginacion_por_cursor() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;

    for micro in [i64::MIN, i64::MAX] {
        let path = format!("/v1/posts?cursor={micro}:{}", uuid::Uuid::nil());
        let resp = get_resp(&base, &path, Some(&a.session_token)).await;
        expect_error(resp, 400, "bad_request").await;
    }

    // Nota: 3 publicaciones exactas, el límite anti-spam del config de prueba
    // es 3/hora; se pagina con limit=1 para recorrerlas por cursor.
    for i in 0..3 {
        post_pb::<CreatePostRequest, Post>(
            &base,
            "/v1/posts",
            &CreatePostRequest {
                content: format!("pagina {i}"),
                idempotency_key: String::new(),
                ..Default::default()
            },
            Some(&a.session_token),
        )
        .await;
    }

    let resp = get_resp(&base, "/v1/posts?limit=1", Some(&a.session_token)).await;
    let page1: ListPostsResponse = pb(resp).await;
    assert_eq!(page1.posts.len(), 1);
    assert!(page1.has_more);

    let cursor = page1.next_cursor.clone();
    let resp = get_resp(
        &base,
        &format!("/v1/posts?limit=2&cursor={cursor}"),
        Some(&a.session_token),
    )
    .await;
    let page2: ListPostsResponse = pb(resp).await;
    assert_eq!(page2.posts.len(), 2);
    assert!(!page2.has_more);

    // Sin solapamiento entre páginas.
    let ids1: Vec<_> = page1.posts.iter().map(|p| p.id.clone()).collect();
    for p in &page2.posts {
        assert!(!ids1.contains(&p.id), "las páginas no deben solaparse");
    }
}

#[tokio::test]
async fn eliminar_publicacion_propia_y_rechazo_ajena() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let a = create_identity(&base).await;
    let b = create_identity(&base).await;

    let post: Post = post_pb(
        &base,
        "/v1/posts",
        &CreatePostRequest {
            content: "mio".into(),
            idempotency_key: String::new(),
            ..Default::default()
        },
        Some(&a.session_token),
    )
    .await;

    // B no puede eliminar el post de A → 403.
    let resp = client()
        .delete(format!("{base}/v1/posts/{}", post.id))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", b.session_token))
        .send()
        .await
        .unwrap();
    expect_error(resp, 403, "forbidden").await;

    // A sí puede.
    let resp = client()
        .delete(format!("{base}/v1/posts/{}", post.id))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", a.session_token))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    let resp = get_resp(&base, "/v1/posts?limit=50", Some(&a.session_token)).await;
    let feed: ListPostsResponse = pb(resp).await;
    assert!(!feed.posts.iter().any(|p| p.id == post.id));
}

#[tokio::test]
async fn rechaza_protocolo_sin_version() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let resp = client()
        .get(format!("{base}/v1/posts"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        resp.status().as_u16(),
        400,
        "sin X-Fun-Protocol debe rechazar"
    );
}

#[tokio::test]
async fn presencia_responde_un_contador() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let id = create_identity(&base).await;
    // Una petición autenticada toca presencia.
    let _ = get_resp(&base, "/v1/posts", Some(&id.session_token)).await;
    let resp = client()
        .get(format!("{base}/v1/presence"))
        .header("X-Fun-Protocol", "1")
        .send()
        .await
        .unwrap();
    let presence: PresenceResponse = pb(resp).await;
    assert!(
        presence.online_users >= 1,
        "debe haber al menos 1 conectado tras autenticar"
    );
}

// ---------- seguridad anti-hordas (capas per-IP y ráfagas) ----------

/// Un cliente que publica dos veces en pocos segundos: la segunda debe
/// rechazarse con 429 (la capa de ráfaga frena el "una publicación por segundo").
#[tokio::test]
async fn rafaga_impide_publicar_dos_veces_seguidas() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.post_burst_seconds = 60;
        c.post_limit_per_hour = 100;
    })
    .await;
    let id = create_identity(&base).await;

    let mk = |content: &str| {
        CreatePostRequest {
            content: content.into(),
            idempotency_key: String::new(),
            ..Default::default()
        }
        .encode_to_vec()
    };

    let first = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(mk("primera"))
        .send()
        .await
        .unwrap();
    assert_eq!(first.status().as_u16(), 200, "la primera debe pasar");

    let second = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(mk("segunda"))
        .send()
        .await
        .unwrap();
    expect_error(second, 429, "rate_limited").await;
}

/// Un atacante desde una IP no puede martillear mutaciones sin importar
/// cuántas identidades fabrique: el guardián per-IP corta la ración entera.
#[tokio::test]
async fn guardia_por_ip_corta_hordas_de_mutaciones() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.mutate_limit_per_ip_per_minute = 4; // identidad + 3 publicaciones
        c.post_limit_per_hour = 100;
    })
    .await;
    let id = create_identity(&base).await; // mutación 1 (POST /v1/identity)

    let mk = |content: &str| {
        CreatePostRequest {
            content: content.into(),
            idempotency_key: String::new(),
            ..Default::default()
        }
        .encode_to_vec()
    };

    for i in 0..3 {
        // mutaciones 2, 3 y 4
        let resp = client()
            .post(format!("{base}/v1/posts"))
            .header("X-Fun-Protocol", "1")
            .header("Content-Type", "application/x-protobuf")
            .header("Authorization", format!("Bearer {}", id.session_token))
            .body(mk(&format!("horda {i}")))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 200, "dentro del cupo per-IP pasa");
    }

    // Mutación 5 desde la misma red: ni siquiera puede fabricar otra identidad
    // (el guardián per-IP actúa antes de la sesión y del handler).
    let resp = client()
        .post(format!("{base}/v1/identity"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .body(CreateIdentityRequest::default().encode_to_vec())
        .send()
        .await
        .unwrap();
    expect_error(resp, 429, "rate_limited").await;

    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(mk("horda 4"))
        .send()
        .await
        .unwrap();
    expect_error(resp, 429, "rate_limited").await;
}

/// Detrás del proxy (Render) la IP real llega en X-Forwarded-For: cada IP
/// tiene su propio bucket; una IP saturada no afecta a las demás.
#[tokio::test]
async fn forwarded_for_da_buckets_independientes_por_ip() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.mutate_limit_per_ip_per_minute = 2;
        c.identity_limit_per_ip_per_day = 100;
    })
    .await;

    let mk_identity = |xff: &str| {
        client()
            .post(format!("{base}/v1/identity"))
            .header("X-Fun-Protocol", "1")
            .header("X-Forwarded-For", xff)
            .header("Content-Type", "application/x-protobuf")
            .body(CreateIdentityRequest::default().encode_to_vec())
    };

    // IP A: dos mutaciones OK…
    assert_eq!(
        mk_identity("203.0.113.10")
            .send()
            .await
            .unwrap()
            .status()
            .as_u16(),
        200
    );
    assert_eq!(
        mk_identity("203.0.113.10")
            .send()
            .await
            .unwrap()
            .status()
            .as_u16(),
        200
    );
    // …la tercera desde la misma IP saturada: 429…
    let resp = mk_identity("203.0.113.10").send().await.unwrap();
    expect_error(resp, 429, "rate_limited").await;
    // …pero otra IP (IP B) no está afectada.
    let resp = mk_identity("198.51.100.7").send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 200, "bucket distinto, debe pasar");

    // La IP falsa que el cliente INTENTA inyectar a la izquierda no engaña:
    // se usa la más a la derecha (la que añadió el proxy de confianza).
    let resp = mk_identity("1.2.3.4, 203.0.113.10").send().await.unwrap();
    expect_error(resp, 429, "rate_limited").await;
}

/// La creación de identidades por IP se aplica también tras el proxy.
#[tokio::test]
async fn creacion_de_identidades_limite_por_ip_con_forwarded_for() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.identity_limit_per_ip_per_day = 2;
        c.mutate_limit_per_ip_per_minute = 100_000;
    })
    .await;

    let mk = |xff: &str| {
        client()
            .post(format!("{base}/v1/identity"))
            .header("X-Fun-Protocol", "1")
            .header("X-Forwarded-For", xff)
            .header("Content-Type", "application/x-protobuf")
            .body(CreateIdentityRequest::default().encode_to_vec())
    };

    assert_eq!(
        mk("203.0.113.20").send().await.unwrap().status().as_u16(),
        200
    );
    assert_eq!(
        mk("203.0.113.20").send().await.unwrap().status().as_u16(),
        200
    );
    // Tercera identidad del día desde la misma red: rechazada.
    expect_error(
        mk("203.0.113.20").send().await.unwrap(),
        429,
        "rate_limited",
    )
    .await;
    // Otra red sigue creando con normalidad.
    assert_eq!(
        mk("198.51.100.9").send().await.unwrap().status().as_u16(),
        200
    );
}

/// Cambiar de nombre tiene su propio límite (antes no existía: abuso barato).
#[tokio::test]
async fn cambiar_de_nombre_tiene_limite_propio() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let id = create_identity(&base).await;
    let token = id.session_token.clone();

    // 5 cambios permitidos (límite por hora)…
    for i in 0..5 {
        let resp = client()
            .post(format!("{base}/v1/identity/name"))
            .header("X-Fun-Protocol", "1")
            .header("Content-Type", "application/x-protobuf")
            .header("Authorization", format!("Bearer {token}"))
            .body(
                UpdateNameRequest {
                    display_name: format!("Cambista-{i}"),
                }
                .encode_to_vec(),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 200, "los primeros 5 cambios pasan");
    }
    // …el 6.º se rechaza.
    let resp = client()
        .post(format!("{base}/v1/identity/name"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {token}"))
        .body(
            UpdateNameRequest {
                display_name: "Cambista-6".into(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 429, "rate_limited").await;
}

// ---------- FUN SECURE R2: capas anti-abuso nuevas ----------

/// El PoW es obligatorio para publicar (con dificultad > 0): sin desafío se
/// rechaza, con desafío resuelto se publica y el desafío no se puede reutilizar.
#[tokio::test]
async fn publicacion_exige_prueba_de_trabajo() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.pow_difficulty_bits = 8;
        c.post_burst_seconds = 0;
    })
    .await;
    let id = create_identity(&base).await;

    // Sin PoW: rechaza con 400 pow_required.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "sin pow".into(),
                idempotency_key: String::new(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "pow_required").await;

    // Pide el desafío, lo resuelve y publica.
    let ch: PowChallengeResponse = pb(client()
        .get(format!("{base}/v1/pow/challenge"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .send()
        .await
        .unwrap())
    .await;
    assert_eq!(ch.difficulty_bits, 8);
    let salt = funfun_server::hex::decode(&ch.salt).unwrap();
    let nonce = funfun_server::pow::solve_nonce(&salt, &ch.challenge_id, ch.difficulty_bits);

    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "con pow".into(),
                idempotency_key: String::new(),
                pow_challenge_id: ch.challenge_id.clone(),
                pow_nonce: nonce,
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200, "PoW válido debe pasar");

    // El mismo desafío no se puede reutilizar.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "otra vez".into(),
                idempotency_key: String::new(),
                pow_challenge_id: ch.challenge_id,
                pow_nonce: nonce,
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "pow_required").await;
}

/// El mismo contenido pegado dos veces se rechaza (anti "pegar el mismo spam
/// 50 veces"), aunque cambie la clave de idempotencia.
#[tokio::test]
async fn contenido_duplicado_se_rechaza() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.post_burst_seconds = 0;
    })
    .await;
    let id = create_identity(&base).await;

    let mk = |key: &str| {
        CreatePostRequest {
            content: "spam repetido igualito".into(),
            idempotency_key: key.into(),
            ..Default::default()
        }
        .encode_to_vec()
    };

    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(mk("clave-1"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // Mismo contenido (u otra capitalización/espacios) → 409 conflict.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "SPAM   repetido   IGUALITO".into(),
                idempotency_key: "clave-2".into(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 409, "conflict").await;
}

/// El interruptor de emergencia pausa publicaciones al instante y las
/// lecturas siguen funcionando; al apagarlo todo vuelve a la normalidad.
#[tokio::test]
async fn interruptor_de_emergencia_pausa_publicaciones() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.post_burst_seconds = 0;
    })
    .await;
    let id = create_identity(&base).await;

    let admin = |msg: AdminKillSwitchRequest| {
        client()
            .post(format!("{base}/v1/admin/killswitch"))
            .header("X-Fun-Protocol", "1")
            .header("Content-Type", "application/x-protobuf")
            .header("Authorization", "Bearer test-admin-token")
            .body(msg.encode_to_vec())
    };

    let resp = admin(AdminKillSwitchRequest {
        enabled: true,
        reason: "ataque de spam".into(),
    })
    .send()
    .await
    .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // Publicar → 503 maintenance; leer el feed → 200.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "durante el ataque".into(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 503, "maintenance").await;

    let resp = client()
        .get(format!("{base}/v1/posts?limit=10"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200, "las lecturas siguen activas");

    // Se apaga el interruptor y se puede publicar de nuevo.
    let resp = admin(AdminKillSwitchRequest {
        enabled: false,
        reason: String::new(),
    })
    .send()
    .await
    .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(
            CreatePostRequest {
                content: "tras el ataque".into(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
}

/// Un ban de red (CIDR) bloquea TODAS las peticiones desde esa red, con
/// sesión o sin ella, hasta que el administrador lo retire.
#[tokio::test]
async fn ban_de_red_bloquea_todas_las_peticiones() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let id = create_identity(&base).await;

    // Un CIDR malformado se rechaza (probado ANTES de banear la red propia).
    let resp = client()
        .post(format!("{base}/v1/admin/ipbans"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", "Bearer test-admin-token")
        .body(
            AdminIpBanRequest {
                cidr: "no-es-un-cidr".into(),
                ..Default::default()
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    expect_error(resp, 400, "bad_request").await;

    // Banea la red de pruebas (loopback /8).
    let resp = client()
        .post(format!("{base}/v1/admin/ipbans"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", "Bearer test-admin-token")
        .body(
            AdminIpBanRequest {
                cidr: "127.0.0.0/8".into(),
                reason: "horda de spam".into(),
                until_unix: 0,
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // Lectura autenticada desde la red baneada → 403 banned.
    let resp = client()
        .get(format!("{base}/v1/posts?limit=5"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .send()
        .await
        .unwrap();
    expect_error(resp, 403, "banned").await;
}

/// La sesión queda vinculada al dispositivo que la creó: un token robado
/// usado desde otro dispositivo se rechaza; restaurar con la clave de
/// recuperación re-vincula al dispositivo nuevo.
#[tokio::test]
async fn sesion_vinculada_a_dispositivo() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;

    // Crea la identidad DECLARANDO el dispositivo A.
    let resp = client()
        .post(format!("{base}/v1/identity"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("X-Fun-Device", "dispositivo-alfa-123")
        .body(CreateIdentityRequest::default().encode_to_vec())
        .send()
        .await
        .unwrap();
    let id: IdentityResponse = pb(resp).await;

    // El mismo dispositivo funciona.
    let resp = client()
        .get(format!("{base}/v1/posts?limit=5"))
        .header("X-Fun-Protocol", "1")
        .header("X-Fun-Device", "dispositivo-alfa-123")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // Otro dispositivo con el MISMO token → 403 (token robado).
    let resp = client()
        .get(format!("{base}/v1/posts?limit=5"))
        .header("X-Fun-Protocol", "1")
        .header("X-Fun-Device", "dispositivo-robado-456")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .send()
        .await
        .unwrap();
    expect_error(resp, 403, "forbidden").await;

    // Restaurar con la clave re-vincula al dispositivo nuevo.
    let resp = client()
        .post(format!("{base}/v1/identity/restore"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("X-Fun-Device", "dispositivo-nuevo-789")
        .body(
            RestoreIdentityRequest {
                recovery_key: id.recovery_key.clone(),
            }
            .encode_to_vec(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200, "restaurar re-vincula");
    let nuevo: IdentityResponse = pb(resp).await;

    let resp = client()
        .get(format!("{base}/v1/posts?limit=5"))
        .header("X-Fun-Protocol", "1")
        .header("X-Fun-Device", "dispositivo-nuevo-789")
        .header("Authorization", format!("Bearer {}", nuevo.session_token))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
}

/// El detector de velocidad frena ráfagas sostenidas y el castigo progresivo
/// deja de permitir reintentos gratis.
#[tokio::test]
async fn detector_de_velocidad_frena_rafagas_sostenidas() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app_with(true, |c| {
        c.post_burst_seconds = 0;
        c.post_limit_per_hour = 100;
        c.velocity_posts_per_minute = 2;
    })
    .await;
    let id = create_identity(&base).await;

    let mk = |content: String| {
        CreatePostRequest {
            content,
            ..Default::default()
        }
        .encode_to_vec()
    };

    for i in 0..2 {
        let resp = client()
            .post(format!("{base}/v1/posts"))
            .header("X-Fun-Protocol", "1")
            .header("Content-Type", "application/x-protobuf")
            .header("Authorization", format!("Bearer {}", id.session_token))
            .body(mk(format!("rápida {i}: texto distinto cada vez")))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status().as_u16(), 200, "dentro del cupo de velocidad");
    }

    // Tercera en menos de 60 s: supera el máximo sostenido → 429 con aviso.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(mk("tercera rapidísima: texto distinto".into()))
        .send()
        .await
        .unwrap();
    expect_error(resp, 429, "rate_limited").await;

    // Insistir sigue costando: la escalera de castigo está activa.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", id.session_token))
        .body(mk("cuarta rapidísima: texto distinto".into()))
        .send()
        .await
        .unwrap();
    expect_error(resp, 429, "rate_limited").await;
}

// ---------- FUN GUARD R2: panel de administración ----------

/// URL base del panel para las pruebas (ruta secreta del config de test).
fn panel(base: &str) -> String {
    format!("{base}/panel-de-prueba-0123456789abcdef")
}

/// Helper JSON: POST al panel con (o sin) token de sesión.
async fn panel_post(
    base: &str,
    path: &str,
    body: serde_json::Value,
    token: Option<&str>,
) -> reqwest::Response {
    let mut req = client()
        .post(format!("{}/api/{path}", panel(base)))
        .header("Content-Type", "application/json");
    if let Some(t) = token {
        req = req.header("Authorization", format!("Bearer {t}"));
    }
    req.json(&body).send().await.unwrap()
}

/// Helper JSON: GET al panel con token de sesión.
async fn panel_get(base: &str, path: &str, token: &str) -> reqwest::Response {
    client()
        .get(format!("{}/api/{path}", panel(base)))
        .header("Authorization", format!("Bearer {token}"))
        .send()
        .await
        .unwrap()
}

/// La página del panel carga igual con y sin slash final: `nest` solo cubre
/// la variante exacta del prefijo y la URL con barra devolvía 404.
#[tokio::test]
async fn panel_pagina_con_y_sin_slash_final() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    for url in [panel(&base), format!("{}/", panel(&base))] {
        let resp = client().get(&url).send().await.unwrap();
        assert_eq!(resp.status().as_u16(), 200, "debe cargar {url}");
        let body = resp.text().await.unwrap();
        assert!(body.contains("FUN GUARD"), "es la página del panel");
    }
}

/// El flujo completo del panel: login SOLO con el ADMIN_TOKEN (la clave de
/// recuperación ya no sirve), anuncios visibles en el feed, filtro de
/// palabras con error genérico, métricas y revocación de sesión al cerrar.
#[tokio::test]
async fn panel_flujo_completo_de_administracion() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let admin = create_identity(&base).await;
    let otro = create_identity(&base).await;

    // 1. Las claves de recuperación YA NO sirven para entrar al panel.
    let resp = panel_post(
        &base,
        "login",
        serde_json::json!({"recovery_key": admin.recovery_key}),
        None,
    )
    .await;
    expect_error(resp, 401, "unauthorized").await;

    // 2. Un ADMIN_TOKEN equivocado tampoco.
    let resp = client()
        .post(format!("{}/api/login", panel(&base)))
        .header("Content-Type", "application/json")
        .header("Authorization", "Bearer token-equivocado")
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap();
    expect_error(resp, 401, "unauthorized").await;

    // 3. Login correcto: SOLO el ADMIN_TOKEN del servidor; el raíz de
    //    servicio se crea solo la primera vez.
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

    // 4. La página del panel se sirve en la ruta secreta.
    let resp = client().get(panel(&base)).send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let html = resp.text().await.unwrap();
    assert!(html.contains("FUN GUARD"), "debe servir el panel");

    // 5. Anuncio: se crea desde el panel y aparece en el feed de la app.
    let resp = panel_post(
        &base,
        "announcements",
        serde_json::json!({"text": "Mantenimiento esta noche a las 3", "expires_unix": 0}),
        Some(&token),
    )
    .await;
    assert_eq!(resp.status().as_u16(), 200, "crear anuncio");
    let feed: ListPostsResponse = pb(client()
        .get(format!("{base}/v1/posts?limit=10"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", otro.session_token))
        .send()
        .await
        .unwrap())
    .await;
    assert_eq!(feed.announcements.len(), 1, "el anuncio viaja en el feed");
    assert!(feed.announcements[0].text.contains("Mantenimiento"));

    // 6. Filtro de palabras: el post con la palabra recibe un error interno
    //    GENÉRICO (indistinguible de un fallo real).
    let resp = panel_post(
        &base,
        "words",
        serde_json::json!({"word": "palabrota"}),
        Some(&token),
    )
    .await;
    assert_eq!(resp.status().as_u16(), 200, "añadir palabra al filtro");

    let mk = |content: &str| {
        CreatePostRequest {
            content: content.into(),
            ..Default::default()
        }
        .encode_to_vec()
    };
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", otro.session_token))
        .body(mk("que PALABROTA más grande"))
        .send()
        .await
        .unwrap();
    expect_error(resp, 500, "internal").await;

    // Sin la palabra, publica normal.
    let resp = client()
        .post(format!("{base}/v1/posts"))
        .header("X-Fun-Protocol", "1")
        .header("Content-Type", "application/x-protobuf")
        .header("Authorization", format!("Bearer {}", otro.session_token))
        .body(mk("que texto más limpio"))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);

    // 7. Métricas y reportes del panel responden con sesión válida.
    let resp = panel_get(&base, "metrics", &token).await;
    assert_eq!(resp.status().as_u16(), 200);
    let metrics: serde_json::Value = resp.json().await.unwrap();
    assert!(metrics["posts_total"].as_i64().unwrap() >= 1);

    let resp = panel_get(&base, "reports", &token).await;
    assert_eq!(resp.status().as_u16(), 200);

    // 8. Suspensión desde el panel: sesiones revocadas al instante.
    let otro_id = otro.user.as_ref().unwrap().id.clone();
    let resp = panel_post(
        &base,
        "bans",
        serde_json::json!({"user_id": otro_id, "reason": "prueba panel", "until_unix": 0}),
        Some(&token),
    )
    .await;
    assert_eq!(resp.status().as_u16(), 200, "ban desde el panel");

    let resp = client()
        .get(format!("{base}/v1/posts?limit=5"))
        .header("X-Fun-Protocol", "1")
        .header("Authorization", format!("Bearer {}", otro.session_token))
        .send()
        .await
        .unwrap();
    expect_error(resp, 401, "unauthorized").await;

    // 9. Logout revoca la sesión del panel.
    let resp = panel_post(&base, "logout", serde_json::json!({}), Some(&token)).await;
    assert_eq!(resp.status().as_u16(), 200);
    let resp = panel_get(&base, "me", &token).await;
    expect_error(resp, 401, "unauthorized").await;
}

/// El panel exige su propia sesión: ni el token de la app ni nada entra.
#[tokio::test]
async fn panel_requiere_sesion_propia() {
    let _g = TEST_LOCK.lock().await;
    let (base, _pool) = spawn_app(true).await;
    let user = create_identity(&base).await;

    // El token de la app NO vale para el panel.
    let resp = panel_get(&base, "metrics", &user.session_token).await;
    expect_error(resp, 401, "unauthorized").await;

    // Sin token, nada.
    let resp = client()
        .get(format!("{}/api/metrics", panel(&base)))
        .send()
        .await
        .unwrap();
    expect_error(resp, 401, "unauthorized").await;

    // La página del panel SÍ es pública (el login es la barrera real).
    let resp = client().get(panel(&base)).send().await.unwrap();
    assert_eq!(resp.status().as_u16(), 200);
}
