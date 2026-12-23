# Pruebas de FUN FUN v0.1 — RESULTADOS REALES

> Regla de la casa (sección 19 del encargo): **no se inventan resultados**.
> Este documento distingue entre "ejecutado y aprobado", "ejecutado y fallido"
> y "no ejecutado en este entorno".

## Entorno en el que se desarrolló

El desarrollo de v0.1 se hizo en un sandbox **sin Docker, sin Rust, sin
protoc, sin PostgreSQL y sin Android SDK** (sin permisos de root para
instalarlos). Por lo tanto:

| Verificación | Estado |
|---|---|
| Compilación del servidor (`cargo build`) | **NO ejecutada** en sandbox → se ejecutará en CI |
| `cargo clippy -- -D warnings` | **NO ejecutada** en sandbox → CI |
| `cargo test` (integración con PostgreSQL) | **NO ejecutada** en sandbox → CI |
| Compilación del APK (`assembleDebug/Release`) | **NO ejecutada** en sandbox → CI |
| Android Lint / unit tests | **NO ejecutados** en sandbox → CI |
| Validación de `fun.proto` con protoc | **NO ejecutada** en sandbox → CI |
| Revisión manual línea a línea + coherencia proto↔servidor↔app | Ejecutada (no sustituye a la compilación) |

## Cobertura automatizada implementada (se ejecuta en CI)

Job `server` (PostgreSQL real como servicio en GitHub Actions):

1. `healthz_funciona` — health check con ping a BD.
2. `creacion_de_identidades_anonimas_unicas` — formato Anónimo-X-Y-n, unicidad, tokens y recovery key.
3. `sesion_persistente_entre_peticiones` — múltiples peticiones con el mismo token.
4. `crear_publicacion_y_persistir_tras_reinicio` — nueva instancia del servidor sobre la misma BD (persistencia real).
5. `votar_cambiar_y_retirar_voto` — +1, duplicado idempotente, cambio, retirada.
6. `votos_concurrentes_del_mismo_usuario_no_duplican` — 12 votos simultáneos → upvotes == 1 (restricción única).
7. `votos_concurrentes_de_usuarios_distintos_suman` — 5 usuarios → upvotes == 5.
8. `comentarios_respuestas_y_permisos` — responder, rechazo de respuestas anidadas (400), eliminar propio, rechazo ajeno (403), contador.
9. `rechaza_sesiones_invalidas` — token falso → 401.
10. `limita_spam_de_publicaciones` — 3 OK, la 4ª → 429.
11. `reportes_funcionan` — reportar post, duplicado idempotente, vista de admin.
12. `bloqueos_ocultan_contenido_y_impiden_interaccion` — feed sin bloqueados, voto bloqueado → 403, desbloqueo.
13. `idempotencia_evita_publicaciones_duplicadas` — misma clave → mismo post, 1 sola fila.
14. `rechaza_contenido_y_nombres_no_validos` — 2001 chars → 400; nombre corto/ofensivo/imitador → 400; nombre válido OK; colisión → 409.
15. `restauracion_de_identidad_revoca_sesiones_previas` — restore misma identidad, token viejo → 401, clave errónea → 404.
16. `administracion_elimina_y_suspende` — sin token → 401; delete de contenido; ban → 403 banned.
17. `paginacion_por_cursor` — 2 páginas sin solapamiento, has_more correcto.
18. `eliminar_publicacion_propia_y_rechazo_ajena` — 403/200.
19. `rechaza_protocolo_sin_version` — sin `X-Fun-Protocol` → 400.
20. `presencia_responde_un_contador` — contador ≥ 1 tras autenticarse.

Job `android`: `:app:testDebugUnitTest` (formato de tiempo relativo),
`:app:lintDebug`, `:app:assembleDebug`, `:app:assembleRelease` (R8).
Job `protocol`: `protoc --descriptor_set_out` valida el `.proto`.

## Cómo ver los resultados reales

1. GitHub → pestaña **Actions** → workflow "CI" en el commit más reciente.
2. Cada job imprime sus resultados; los APK quedan en **Artifacts**
   (`funfun-apk`) si el job android termina en verde.
3. Si un job falla, el mensaje de error indica el test exacto.

## Lo que NO puede probarse automáticamente aquí

- Experiencia visual real (FALTA: capturas de pantalla — no hay emulador en
  el sandbox; no se inventan).
- Consumo de batería/datos y 60 FPS en gama baja (mediciones pendientes).
- WebSocket en producción (requiere despliegue autorizado por el propietario).
