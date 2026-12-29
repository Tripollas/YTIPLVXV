# PROGRESS.md — Estado de FUN FUN v0.1

Última actualización: 2026-12-23 — CI completo en verde (build, tests, lint y release con R8 verificados en GitHub Actions).

## Implementado (código real en main)

- [x] Respaldo de la implementación legacy en `backup/legacy-funfun`.
- [x] Borrado versionado de `main` sin reutilizar código ni arquitectura anterior.
- [x] `protocol/fun.proto` compartido (identidad, posts, comentarios, votos, social, presencia, WS, admin).
- [x] Esquema PostgreSQL completo con 3 migraciones versionadas (10 tablas, restricciones, índices, FKs).
- [x] Servidor Rust + Axum + SQLx: identidad anónima, sesiones, publicaciones, comentarios, votos transaccionales, reportes, bloqueos, moderación admin, presencia, WebSocket, rate limiting, idempotencia, health checks, apagado controlado, logs sin datos sensibles.
- [x] Dockerfile multi-stage + `render.yaml` para Render.
- [x] App Android nativa (Kotlin + Compose, minSdk 26): tema brutalista, banner, compositor, feed con pull-to-refresh y paginación, votos optimistas con reversión, comentarios expandibles con respuestas, reportes/bloqueos/edición/eliminación/compartir, ajustes (háptica + nombre), smiley Canvas animado (parpadeo, mirada, ánimos), Room cache offline, DataStore, Keystore, R8 en release, icono adaptativo brutalista.
- [x] GitHub Actions: Rust (fmt, clippy, build, tests con PostgreSQL), Android (build, unit tests, lint, APK debug+release como artifacts), validación protoc.
- [x] Documentación: arquitectura, seguridad/threat model, API, despliegue, pruebas, normas, privacidad.

## Verificación

- [x] **Servidor verificado localmente con toolchain real** (Rust 1.100 + protoc 25.3 + PostgreSQL 16.4 portable): `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` OK, `cargo build --release` OK, **`cargo test` 20/20 OK** (detalle y bugs encontrados en `docs/TESTING.md`).
- [x] Correcciones aplicadas a partir de esa verificación: sqlx 0.7→0.8 (0.7 ya no compila en Rust estable), límite físico de display_name (los nombres generados llegan a ~31 chars), 403 `banned` explícito al suspender.
- [x] **CI en verde para los 3 jobs** (verificado en GitHub Actions, run 51452479357 sobre `93da252`): Servidor Rust (fmt, clippy, build, tests con PostgreSQL), Android (`assembleDebug` + `testDebugUnitTest` + `lintDebug` + `assembleRelease` con R8) y validación protoc. La primera compilación real de la app destapó errores que se corrigieron en 4 rondas versionadas: DSL Kotlin de `build.gradle.kts` (debug dentro de `buildTypes`, `import java.util.Base64`, extensor `proto` del plugin 0.9.4), `Icons.Filled.ThumbDown` fuera de `material-icons-core` (ThumbUp rotado 180°), parser protobuf con `ByteArray` (no okio.ByteString), firma de `WebSocketListener.onOpen`, nulabilidad de `ApiException.message`, specs `InfiniteRepeatableSpec` en `FunSmiley`, paquetes correctos (`material3.pulltorefresh.PullToRefreshBox`, `androidx.lifecycle.viewmodel.compose.viewModel`, `ui.graphics.RectangleShape`→`RoundedCornerShape(0)` para `Shapes` de material3) y `-dontwarn com.google.errorprone.annotations.**` para R8 (Tink). Nota: `android-actions/setup-android@v3` quedó eliminado del workflow (su sdkmanager fijo instala el paquete legacy `tools`, ya retirado por Google); se usa el SDK preinstalado del runner. La subida del APK como artifact es no-fatal con retención de 7 días porque la cuota de almacenamiento de artifacts es por cuenta y estaba llena (se recalcula cada 6-12 h): el APK puede no aparecer en el run hasta que la cuota se libere.
- [ ] Capturas de pantalla y medidas de rendimiento: requieren dispositivo/emulador (no se inventan).

## Pendiente / decisiones documentadas (v0.2+)

1. Play Integrity API para distribución por Google Play.
2. Certificate pinning con mecanismo de rotación/recuperación.
3. Rate limiting distribuido (Redis) si hay múltiples instancias.
4. Panel de moderación con cuentas de moderador (hoy: ADMIN_TOKEN).
5. Borrado físico/anonimización de identidades eliminadas con job periódico.
6. Contador de identidades activas junto al de conectados.
7. Edición de nombre con cuota (p. ej. 1 cambio cada 30 días).
8. Deep link completo `funfun://post/{id}` con resaltado del post destino
   (hoy el intent está declarado y se comparte la referencia, pero la app
   abre el feed normal sin navegar al post concreto).
9. Caché Room de comentarios (hoy solo posts).
10. Compresión/batching de frames WS para feed en vivo.

## Notas de entorno de desarrollo

- El sandbox de desarrollo no ejecutó compilaciones (sin toolchains). Todo lo
  compilable/testeable está cableado a CI para que la verificación sea real,
  automática y reproducible.

## v0.1.1 — Endurecimiento anti-spam y ofuscación (2026-12-24)

Cambios solicitados por el propietario tras el primer despliegue real:

- **UI**: eliminados los textos de la bienvenida ("Sin cuentas. Sin correos…"
  y "Hecho para personas, no para algoritmos"); el banner del feed ahora dice
  "BÁRBAROS FUNADOS." (antes "EL INTERNET ES TUYO.").
- **Anti-spam por capas** (motivación: en el fun fun anterior un atacante
  publicaba cada pocos segundos fabricando identidades):
  - Nueva capa **per-IP global** (`server/src/ipguard.rs`): máximo de
    mutaciones (120/min por defecto) y de lecturas (240/min) por IP real,
    con o sin sesión y antes de decodificar el cuerpo.
  - IP real tras el proxy de Render: X-Forwarded-For (entrada más a la
    derecha) solo confiable desde redes internas; desde IP pública la
    cabecera se ignora. Antes los límites "per-IP" usaban la IP del proxy
    (todos los usuarios compartían bucket).
  - Ráfagas por identidad: 1 post / 30 s, 1 comentario / 10 s
    (`POST_BURST_SECONDS`, `COMMENT_BURST_SECONDS`).
  - Nuevos límites donde no existía ninguno: cambiar nombre (5/h),
    rotar sesión (10/h), bloquear (60/h), conexiones WS nuevas por IP (10/min).
  - El límite de identidad ahora se aplica ANTES de decodificar el cuerpo.
  - El `Limiter` expulsa claves muertas (antes crecía sin límite con
    atacantes que rotan claves) y gana tests unitarios con reloj inyectado.
  - Tests de integración nuevos: ráfaga, horda per-IP, buckets por
    X-Forwarded-For, límite de identidades por IP y límite de renombrado.
- **Ofuscación del APK**: `-repackageclasses 'a'` +
  `-allowaccessmodification` (R8 ya elimina SourceFile/LineNumberTable por
  defecto; `-removeattributes` no existe en R8 y se retiró); la URL del
  servidor ya no es una constante (se reconstruye en runtime desde
  `Endpoint.kt`, generado
  por `scripts/gen_endpoint.py`; `BuildConfig.API_BASE_URL` queda vacío en
  release). Ver limitación honesta en SECURITY.md (TLS/SNI).
- **Bugfix Android**: el retroceso de reconexión del WebSocket ya se reinicia
  tras una conexión estable (>60 s); antes crecía hasta 60 s para siempre.

## FUN SECURE R2 — endurecimiento anti-horda (2026-12-24)

Respuesta completa al ataque de spam. Capas nuevas (ver SECURITY.md):

- **Castigo progresivo**: aviso → enfriamiento 60 s → 15 min → 1 h →
  suspensión 24 h → permanente; la suspensión revoca TODAS las sesiones y
  banea en cascada (dispositivo + última IP conocida).
- **PoW para publicar**: SHA-256 con 16 bits de cero (<1 s en móvil, inviable
  para spam masivo); desafíos de un solo uso con TTL de 5 min
  (`/v1/pow/challenge` + solver en `PowSolver.kt` con vector compartido
  probado en CI por ambos lados).
- **Anti-duplicado**: mismo contenido normalizado → 409 durante 30 min.
- **Detector de velocidad**: máximo sostenido de posts/minuto alimenta la
  escalera de castigos.
- **Interruptor de emergencia**: pausa publicaciones/comentarios en vivo
  (`POST /v1/admin/killswitch`) o al arrancar (`FUNFUN_DISABLE_POSTS=1`).
- **Bans de red y dispositivo**: CIDR IPv4 + IPv6 exacta y hashes de
  dispositivo con expiración (`ip_bans`, `device_bans`; migración 0004).
- **Vinculación sesión↔dispositivo**: id propio aleatorio (128 bits, sin
  IMEI) en cabecera `X-Fun-Device`; token desde otro dispositivo → 403;
  restaurar re-vincula.
- **Certificate pinning** (OkHttp + Network Security Config) con la cadena
  real del servidor (GTS WE1 / GTS Root R4) + TLS 1.3 exclusivo.
- **SQLCipher**: la caché Room queda cifrada en disco.
- **Detección suave** de root/emulador/Frida (solo marca, nunca bloquea).
- **CI**: `cargo audit` (informativo) + Dependabot semanal (cargo, gradle,
  actions).
- **docs/OPS.md** nuevo: backups de PostgreSQL, mínimos privilegios,
  no-root, checklist de reacción ante ataque.
- R8 en modo full (`android.enableR8.fullMode=true`).

Tests nuevos: PoW (valida, reusa y rechaza), duplicados, kill switch,
ban de red, device binding y detector de velocidad.

## FUN GUARD R2 — Panel de administración (2026-12-24, fase 2)

Implementado el sistema de administración completo (fases 1-3 del plan):

- **Rol en BD**: `users.role` (user/admin/root) + migración 0005 con
  `admin_sessions`, `announcements`, `word_filter` y `actor_id` en la
  auditoría.
- **Panel web en URL secreta y larga** (`ADMIN_PANEL_PATH`, 64 chars
  aleatorios por defecto): HTML embebido sin dependencias externas, servido
  por el propio Rust en `/​<ruta>/`. Login con clave de recuperación de una
  identidad admin/root, sesión corta (4 h por defecto) separada de la app,
  5 logins por IP/minuto. Bootstrap del raíz con ADMIN_TOKEN + clave.
- **Funciones**: métricas (online, posts/5min/hora, 429, sospechosos, totales),
  cola de reportes, borrar contenido, suspensiones con cascada, bans CIDR y
  de dispositivo, interruptor de emergencia, gestión de admins (solo raíz).
- **Anuncios en el feed** (`announcements`): tarjetas fijas en la primera
  página del feed (proto `Announcement` + campo 5 en `ListPostsResponse`);
  la app las renderiza arriba del todo, solo lectura.
- **Filtro de palabras**: rechazo con error interno GENÉRICO
  ("se ha producido un error al enviar tu funa") — indistinguible de un
  fallo real, sin revelar la causa (anti-tanteo). Cache en memoria.
- Todo lo del panel audita con actor (`actor_id`).
- Ramas: solo `main` (no existen más ramas).

## FUN GUARD R3 — login del panel solo con ADMIN_TOKEN (2026-12-30)

Decisión del propietario: fuera la clave de recuperación como credential
del panel. Un solo campo, un solo secreto.

- **`POST /api/login`** ahora exige la cabecera `Authorization: Bearer
  <ADMIN_TOKEN>`; las claves de recuperación de la app dejan de servir para
  el panel. Sin cuerpo, sin bootstrap.
- **Eliminado `POST /api/bootstrap`** (creación del raíz con ADMIN_TOKEN +
  clave): la identidad raíz de servicio ("FUNFUN Sistema", rol `root`) se
  crea automáticamente en el primer login correcto. Si ya existía un raíz de
  la época del bootstrap, se reutiliza.
- **panel.html**: un único campo ADMIN_TOKEN (type password), sin bloque
  de "primera vez" ni JS de bootstrap. Los 401 del login muestran el
  motivo real del servidor (antes todo era "sesión expirada").
- **Tests**: `tests/panel_bootstrap.rs` retirado (ya no aplica) y creado
  `tests/panel_login.rs` (la página pide el ADMIN_TOKEN y no contiene
  clave de recuperación/bootstrap; login correcto + `/api/me` como root).
  `panel_flujo_completo_de_administracion` actualizado al nuevo flujo.
- Motivación real: el flujo anterior exigía una identidad de app promovida
  por bootstrap antes de poder iniciar sesión; sin ella, entrar al panel era
  imposible (el propietario no llegó a completarlo nunca).
