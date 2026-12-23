# ARQUITECTURA — FUN FUN v0.1

## Visión general

```
┌─────────────────────────┐          HTTPS + protobuf           ┌──────────────────────┐
│   ANDROID (Kotlin)      │ ─────────────────────────────────► │   FUN SERVER (Rust)  │
│                         │   X-Fun-Protocol: 1                 │   Axum + Tokio       │
│  UI Compose brutalista  │ ◄───────────────────────────────── │                      │
│  MVVM + StateFlow       │   errores JSON {code,message}      │  PostgreSQL (SQLx)   │
│  Room (caché feed)      │                                     │  migraciones + tx    │
│  DataStore (prefs)      │ ◄──── WebSocket (presencia) ────── │  presencia en RAM    │
│  Keystore (token)       │                                     │  rate limit en RAM   │
└─────────────────────────┘                                     └──────────────────────┘
```

La base de datos **nunca** se expone a la app: el servidor es la única
autoridad sobre el estado (contadores de votos, nombres únicos, permisos,
límites y moderación se deciden siempre en el servidor).

## Módulos

### android/ (app nativa, MVVM)

| Paquete | Responsabilidad |
|---|---|
| `ui.theme` | FUN DESIGN R1: paleta, tipografía Black, formas rectangulares |
| `ui.components` | FunButton, FunCard, FunAvatar, FunTextField, VoteButtons, FunSmiley (Canvas), FunLoading, estados vacíos |
| `ui.feed` | FeedScreen (banner + compositor + feed + pull-to-refresh + paginación), PostCard (votos, comentarios expandibles, menús, diálogos) |
| `ui.onboarding` | Creación/ restauración de identidad anónima + clave de recuperación |
| `ui.ViewModels` | IdentityViewModel, FeedViewModel (votos optimistas con reversión, idempotencia, WS de presencia, sesión) |
| `data.FunApi` | Cliente OkHttp: protobuf binario sobre HTTPS + WebSocket |
| `data.SecurePrefs` | Token y clave de recuperación cifrados (Android Keystore) |
| `data.SettingsStore` | DataStore: preferencias no sensibles |
| `data.FeedCache` | Room: caché local del feed para lectura sin conexión |
| `di.AppContainer` | DI manual (sin reflection) |

### server/ (Rust)

| Módulo | Responsabilidad |
|---|---|
| `config.rs` | Configuración 100% por variables de entorno |
| `error.rs` | FunError → JSON `{code,message}` con el HTTP correcto |
| `state.rs` | Pool SQLx + presencia (RAM, ventana 120 s) |
| `ratelimit.rs` | Límite por ventana deslizante (spam, identidad por red) |
| `auth.rs` | Tokens opacos (SHA-256+pepper), sesiones 30 d con renovación deslizante, rotación/revocación, guard admin |
| `names.rs` | Generación Anónimo-Adjetivo-Animal-n + filtros ofensivos/reservados |
| `validation.rs` | Limpieza de texto, límites, cursores, UUIDs |
| `routes/identity.rs` | Crear/restaurar identidad, nombre personalizado, rotación de sesión |
| `routes/posts.rs` | Feed con cursor, crear/editar/eliminar (borrado lógico) |
| `routes/comments.rs` | Comentarios + respuestas (profundidad 1) + paginación |
| `routes/votes.rs` | Voto transaccional con bloqueo de fila y recuento en servidor |
| `routes/social.rs` | Reportes y bloqueos |
| `routes/admin.rs` | Moderación con ADMIN_TOKEN + auditoría (moderation_actions) |
| `routes/presence.rs` | Contador HTTP + WebSocket con frames protobuf |

### protocol/

`fun.proto` único para ambas plataformas. Versionado por cabecera
`X-Fun-Protocol`; cambios incompatibles → `funfun.v2`.

### database/

Migraciones `0001`–`0003` (usuarios/sesiones, contenido/votos, moderación/
idempotencia) con claves foráneas, índices parciales para el feed, PK
compuesta en `votes` (anti-duplicados concurrentes) e índices únicos de
nombres y reportes. Documentado en `database/README.md`.

## Flujos clave

**Identidad**: primera apertura → `POST /v1/identity` → servidor genera
nombre + `recovery_key` (se muestra UNA vez) + token de sesión → el APK guarda
token y clave cifrados. Restauración con la clave (revoca sesiones previas).

**Voto**: tap → actualización optimista en Room → `POST /v1/votes` → el
servidor bloquea la fila del post, aplica INSERT … ON CONFLICT contra la PK
(post_id,user_id), recalcula contadores y devuelve la verdad → la UI se
concilia; si falla, se revierte al estado previo.

**Feed**: `GET /v1/posts?cursor&limit` — keyset pagination por
`(created_at, id)` con índice parcial `WHERE deleted_at IS NULL`; filtra
bloqueados y suspendidos; devuelve `online_users` real. Caché Room se muestra
al instante (offline-first).

**Presencia**: cada petición autenticada y cada ping WS refrescan una entrada
en RAM (120 s). Un broadcast cada 15 s emite el contador a los WebSockets
activos. Sin persistencia ni IPs.

## Rendimiento

- Sin reflexión ni DI pesado; protobuf-lite; R8 + `opt-level = "z"` y LTO en release.
- Conexiones WS solo en primer plano (ON_RESUME/ON_PAUSE); pings cada 30 s.
- Índices parciales + keyset pagination: O(log n) por página.
- Objetivos (orientativos): APK < 25 MB, inicio < 2 s, 60 FPS.
