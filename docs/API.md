# FUN SECURE R1 — API HTTP v1

Todas las peticiones `/v1/*` exigen la cabecera `X-Fun-Protocol: 1` (400 si falta).
Cuerpos y respuestas: `application/x-protobuf` (mensajes de `protocol/fun.proto`).
Errores: JSON `{"code","message"}` con HTTP 400/401/403/404/409/429/500.

Autenticación: cabecera `Authorization: Bearer <session_token>` en todo lo
que pertenece a una identidad.

## Pública

| Método | Ruta | Mensaje petición → respuesta | Notas |
|---|---|---|---|
| GET | `/healthz` | — → texto `ok` | health check Render (ping a BD) |
| POST | `/v1/identity` | `CreateIdentityRequest` → `IdentityResponse` | crea identidad anónima + sesión + recovery key (se muestra una vez). Límite por red |
| POST | `/v1/identity/restore` | `RestoreIdentityRequest` → `IdentityResponse` | recupera identidad por recovery key; revoca sesiones previas |
| GET | `/v1/presence` | — → `PresenceResponse` | contador real de conectados |
| GET | `/v1/ws` | WebSocket (primer frame `WsClientFrame.auth_token`) | frames: `online_users`, `pong`, `error` |

## Autenticadas (Bearer token)

| Método | Ruta | Petición → respuesta | Notas |
|---|---|---|---|
| POST | `/v1/identity/name` | `UpdateNameRequest` → `User` | 3-24 chars; filtro ofensivo/reservado; 409 si ocupado |
| POST | `/v1/session/rotate` | `RotateSessionRequest` → `SessionResponse` | rota el token y revoca el actual |
| GET | `/v1/posts?cursor&limit` | — → `ListPostsResponse` | feed cronológico; limit 1-50; cursor opaco; incluye `online_users` |
| POST | `/v1/posts` | `CreatePostRequest` → `Post` | máx. 2000 chars; idempotencia vía `idempotency_key` |
| PATCH | `/v1/posts/{id}` | `EditPostRequest` → `Post` | solo autor |
| DELETE | `/v1/posts/{id}` | — → `Empty` | solo autor; borrado lógico |
| GET | `/v1/posts/{id}/comments?cursor&limit` | — → `ListCommentsResponse` | orden cronológico; limit 1-100 |
| POST | `/v1/posts/{id}/comments` | `CreateCommentRequest` → `Comment` | `parent_id` solo a comentarios raíz (profundidad 1) |
| DELETE | `/v1/comments/{id}` | — → `Empty` | solo autor; placeholder "eliminado" |
| POST | `/v1/votes` | `VoteRequest{post_id, value}` → `Post` | value ∈ {1,0,-1}; 0 = retirar; devuelve contadores reales |
| POST | `/v1/reports` | `ReportRequest` → `Empty` | motivo 1-5; duplicado = éxito (idempotente) |
| POST | `/v1/blocks` | `BlockRequest` → `Empty` | oculta contenido del autor |
| DELETE | `/v1/blocks/{userId}` | — → `Empty` | desbloquear |
| GET | `/v1/blocks` | — → `ListBlocksResponse` | lista de bloqueados |

## Solo administración (`Authorization: Bearer ADMIN_TOKEN`)

| Método | Ruta | Petición → respuesta |
|---|---|---|
| GET | `/v1/admin/reports?status=` | — → `ListReportsResponse` (con vista previa del contenido) |
| POST | `/v1/admin/reports/{id}/status` | `SetReportStatusRequest` → `Empty` |
| POST | `/v1/admin/content` | `AdminDeleteRequest` → `Empty` (elimina post/comentario y marca reportes como actioned) |
| POST | `/v1/admin/bans` | `AdminBanRequest` → `Empty` (cada petición de la identidad suspendida recibe 403 `banned`) |
| POST | `/v1/admin/unbans` | `AdminUnbanRequest` → `Empty` |

## Códigos de error

| code | HTTP | Significado |
|---|---|---|
| bad_request | 400 | mensaje malformado o datos inválidos |
| unauthorized | 401 | token ausente/inválido/revocado |
| forbidden | 403 | operación sobre contenido ajeno o autor bloqueado |
| banned | 403 | identidad suspendida (con motivo y fecha) |
| not_found | 404 | recurso inexistente o eliminado |
| conflict | 409 | nombre ya en uso |
| rate_limited | 429 | límite de spam alcanzado |
| internal | 500 | error del servidor (sin detalles) |

## Límites por defecto (configurables por entorno)

posts: 10/hora · comentarios: 40/hora · votos: 60/minuto · reportes: 10/hora ·
identidades: 8/día por red · post: 2000 chars · comentario: 500 chars ·
nombre: 3-24 chars.
