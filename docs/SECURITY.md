# FUN SECURE R1 — Seguridad y modelo de amenazas

## Supuestos (threat model)

Asumimos lo peor y se diseñó para eso:

1. El APK puede descompilarse: todo lo que viva dentro del APK es público.
2. El tráfico puede inspeccionarse: protobuf NO es cifrado, solo formato.
3. Cualquiera puede escribir un cliente alternativo contra la API pública.
4. El sistema debe seguir siendo seguro en ese escenario.

Conclusión: **toda decisión de seguridad vive en el servidor**. El APK solo
guarda credenciales propias de forma cifrada y nunca contiene secretos globales.

## Protección del APK

- R8 activado (`isMinifyEnabled` + `isShrinkResources`): ofuscación y poda.
- Ofuscación endurecida: `-repackageclasses 'a'` aplana los paquetes de la
  app (un decompilador no reconstruye la estructura del proyecto) y
  `-allowaccessmodification` maximiza renombrados/fusiones. R8 elimina por
  defecto `SourceFile`/`LineNumberTable` (no se piden en `-keepattributes`):
  los stack traces de un APK filtrado no revelan archivos ni líneas.
- **Dirección del servidor oculta en el binario**: en release la URL no
  existe como constante (ni en `BuildConfig` ni en strings); se reconstruye
  en runtime desde fragmentos enteros codificados (`data/Endpoint.kt`,
  regenerable con `scripts/gen_endpoint.py`). Honestidad ante todo: esto es
  ofuscación, no criptografía — TLS/SNI revela el host a un observador de la
  red del dispositivo; lo que evita es que aparezca en `strings` del APK.
- Logs de depuración eliminados en release (`assumenosideeffects`).
- `debuggable` no se activa en release (por defecto).
- Token de sesión y clave de recuperación en `EncryptedSharedPreferences`
  con clave maestra AES-256-GCM de Android Keystore.
- Sin IMEI, teléfono, Advertising ID ni datos personales innecesarios.
- Sin claves privadas, contraseñas de PostgreSQL ni credenciales admin en el
  APK (la firma de release usa secretos externos de CI, nunca archivos en el repo).
- Play Integrity API: evaluado como trabajo futuro para distribución en Play
  (ver `docs/PROGRESS.md`); no se incluyó en v0.1 para no atar la app a Play.
- Certificate pinning ACTIVADO (FUN SECURE R2) en dos capas: OkHttp
  `CertificatePinner` (leaf actual + intermedio GTS WE1 + raíz GTS Root R4)
  y `pin-set` en Network Security Config con vencimiento de respaldo. Con la
  raíz e intermedio pineados, la renovación del leaf (cada ~90 días) no
  rompe nada. **Procedimiento si Render cambia de autoridad certificadora**:
  1. `openssl s_client -connect ytiplvxv.onrender.com:443 -showcerts`
  2. Recalcular pines: `openssl x509 -in cert.pem -noout -pubkey | openssl pkey -pubin -outform DER | openssl dgst -sha256 -binary | openssl base64`
  3. Actualizar `FunApi.kt` (pinner) y `network_security_config.xml` (pin-set).
  4. Publicar nueva versión. La app vieja seguiría conectándose por el
     pin-set de la plataforma, que expira y cae a validación estándar.
- TLS 1.3 exclusivo en el cliente (`ConnectionSpec` con solo `TLS_1_3`):
  versiones viejas del protocolo quedan desactivadas en la app.
- Caché local cifrada: Room abre la base con SQLCipher (AES-256); la frase
  de paso (256 bits aleatorios por instalación) vive en
  EncryptedSharedPreferences.
- Detección suave de entornos manipulados (`util/EnvCheck.kt`): root,
  emulador o Frida marcan las peticiones con `X-Fun-Env-Risky: 1`; la app
  NUNCA bloquea por sí sola (evita molestar a usuarios legítimos).

## Protección de comunicaciones

- HTTPS obligatorio (`cleartextTrafficPermitted="false"` salvo 10.0.2.2/localhost en debug).
- Protocol Buffers como formato binario (no confidencial por sí mismo).
- Versionado del protocolo: cabecera `X-Fun-Protocol: 1`, rechazo con 400.
- Tokens de sesión opacos de 32 bytes; en BD solo `SHA-256(pepper, token)`.
- Expiración 30 días con renovación deslizante; rotación explícita
  (`POST /v1/session/rotate`); revocación al restaurar identidad o al ser suspendido.
- Idempotencia (`idempotency_keys`) para crear posts/comentarios ante
  reintentos de red: mismo `Idempotency-Key` → mismo recurso, sin duplicados.
- Límite de tamaño de cuerpo: 64 KB por petición.
- Validación estricta de mensajes: protobuf malformado → 400; texto con
  caracteres de control, longitud excesiva o vacío → 400.

## Protección del servidor

| Amenaza | Defensa implementada |
|---|---|
| Inyección SQL | SQLx con consultas 100% parametrizadas; cero concatenación de entrada |
| Suplantación de identidad | Nombres únicos por índice `LOWER(display_name)`; prefijo "Anónimo-" y nombres reservados bloqueados |
| Manipulación de votos | PK compuesta (post_id,user_id) + transacción con `FOR UPDATE`; contadores recalculados en servidor; el cliente jamás envía totales |
| Votos duplicados concurrentes | `INSERT … ON CONFLICT DO UPDATE WHERE votes.value <> EXCLUDED.value` |
| Spam por identidad | Capas por usuario: ráfaga (1 post cada 30 s, 1 comentario cada 10 s) + cupo por hora + votos/minuto + reportes/hora + cambios de nombre (5/h) + rotación de sesión (10/h) + bloqueos (60/h) |
| Hordas multi-identidad (un atacante fabrica identidades nuevas) | **Guardián per-IP global**: máximo de mutaciones (POST/PATCH/DELETE) y de lecturas (GET) por IP y minuto, con o sin sesión; actúa antes de decodificar el cuerpo |
| Creación masiva de identidades | Límite por red (IP real tras el proxy vía X-Forwarded-For; en memoria, nunca persistida ni expuesta) |
| Falsear la IP con cabeceras | X-Forwarded-For solo se confía cuando la conexión llega del proxy interno (loopback/privada/CGNAT) y se toma la entrada MÁS A LA DERECHA (la que añadió el proxy); desde una IP pública la cabecera se ignora |
| Conexiones WebSocket masivas | Máximo de conexiones nuevas por IP y minuto (10 por defecto) |
| Saturación de peticiones | Todas las capas anteriores + límite de cuerpo + límites de página (50 posts / 100 comentarios) |
| Manipulación de parámetros | UUIDs validados, cursores validados, límites ajustados en servidor |
| Sesiones robadas | Tokens hasheados con pepper; rotación; revocación en restauración; suspensión verificada en cada petición (403 banned) |
| Mensajes malformados | decodificación protobuf defensiva (nunca panic), errores 400 |
| Escalada de privilegios | Endpoints admin separados con token solo en el servidor; comparación por hash; auditoría en `moderation_actions` |
| Contenido ajeno | Edición/eliminación solo del autor (comprobado en SQL); 403 vs 404 distinguibles |
| Recursos ajenos | Bloqueos ocultan contenido e impiden interactuar con autores bloqueados |

## Privacidad

- No se almacenan correos, teléfonos, IPs (ni en BD ni en logs), ubicaciones
  ni identificadores de dispositivo/publicidad.
- La presencia es un mapa en RAM con ventana de 120 s.
- Logs estructurados (`tracing`) con rutas y estados HTTP, sin cuerpos ni IPs.
- Borrado lógico de contenido; `users.status='deleted'` para eliminar cuentas
  y revocar sesiones asociadas (el borrado físico se planifica en v0.2).

## Limitaciones honestas de v0.1

1. **Rate limiting en memoria**: si el servidor escala a varias instancias,
   los límites dejan de ser globales (migración a Redis pendiente). El
   limitador expulsa claves muertas para no crecer sin límite, pero un ataque
   con miles de IPs distintas sigue siendo un escenario de v0.2 (Redis o
   mitigación en el borde).
2. **Sin Play Integrity ni anti-emulador**: un cliente alternativo puede
   llamar a la API; por eso TODA la validación está en el servidor y los
   daños posibles se limitan a lo que cualquier usuario puede hacer.
3. **Sin certificate pinning** (decisión documentada arriba).
4. **ADMIN_TOKEN por cabecera**: sencillo y funcional; para un equipo de
   moderación conviene un panel con cuentas de moderador (v0.2+).
5. **Secretos de CI**: la firma release depende de secretos que el propietario
   debe configurar; sin ellos se genera APK release sin firmar.

## FUN SECURE R2 — endurecimiento anti-horda (post-ataque)

Respuesta al ataque de "publicaciones cada segundo". Defensa en profundidad:
cada capa funciona aunque las demás fallen.

### Capas del servidor (en orden de ejecución)

| Capa | Qué hace | Configuración |
|---|---|---|
| Lista negra | Bans de red (CIDR IPv4 / IPv6 exacta) y de dispositivo con expiración; aplican ANTES de cualquier límite | `POST /v1/admin/ipbans`, `POST /v1/admin/devicebans` |
| Límites per-IP | Lecturas, mutaciones y sockets nuevos con cupos separados por IP real (X-Forwarded-For, entrada derecha) | `READ_/MUTATE_/WS_LIMIT_PER_IP_PER_MINUTE` |
| Interruptor de emergencia | Pausa publicaciones y comentarios EN VIVO; las lecturas siguen | `POST /v1/admin/killswitch`, `FUNFUN_DISABLE_POSTS=1` al arrancar |
| Castigo progresivo | Cada ofensa escala: aviso → enfriamiento (60 s, 15 min, 1 h) → suspensión 24 h → permanente; la suspensión REVOCAL LAS SESIONES y banea en cascada (dispositivo + última IP) | fijo en `abuse.rs` |
| Ráfagas por identidad | 1 publicación / 30 s, 1 comentario / 10 s | `POST_BURST_SECONDS`, `COMMENT_BURST_SECONDS` |
| Detector de velocidad | Máximo sostenido de publicaciones por minuto; superarlo alimenta el castigo | `VELOCITY_POSTS_PER_MINUTE` (6) |
| PoW (prueba de trabajo) | Para PUBLICAR: el cliente resuelve SHA-256 con `POW_DIFFICULTY_BITS` ceros iniciales (<1 s en un móvil; inviable para spam masivo). Verificación del servidor: 1 hash | `POW_DIFFICULTY_BITS` (16), `POW_CHALLENGE_TTL_SECONDS` (300) |
| Anti-duplicado | El mismo contenido normalizado (minúsculas, espacios colapsados) no puede volver a publicarse en la ventana | `DUPLICATE_WINDOW_SECONDS` (1800) |
| Cupos por identidad | Publicaciones/hora, comentarios/hora, votos/minuto | `*_LIMIT_*` |

### Vinculación sesión ↔ dispositivo

- La app genera un id de dispositivo PROPIO (128 bits aleatorios por
  instalación, sin IMEI ni identificadores del sistema) y lo envía en la
  cabecera `X-Fun-Device`; el servidor guarda SHA-256(pepper, id).
- Primera petición con cabecera: el usuario ADOPTA el dispositivo.
- Ya vinculado: el mismo token desde OTRO dispositivo → 403 (token robado).
- Restaurar con la clave de recuperación re-vincula al dispositivo nuevo
  (la clave manda: cambiar de teléfono funciona).
- Ban en cascada: al suspender a alguien se revocan sus sesiones y quedan
  bloqueados su último dispositivo y su última IP conocidos.

### Qué NO es (honestidad)

- El PoW, la ofuscación y el device binding SUBEN EL COSTO del ataque; no
  son criptografía infalible. La autoridad sigue siendo el servidor y sus
  límites por IP, que son la capa que frena a un atacante con identidades
  desechables.
- El observador de red del dispositivo sigue viendo el host por TLS/SNI.

## FUN GUARD R2 — Panel de administración

- **URL secreta y larga** (`ADMIN_PANEL_PATH`): el panel vive en una ruta
  aleatoria de 64 caracteres, difícil de descubrir por sondeo. Honradez: ese
  default vive en un repo PÚBLICO — en producción fija un valor privado en
  las variables de entorno de Render. El secreto es una capa extra, no la
  seguridad: la barrera real es el login.
- **Login con doble verificación**: solo entra una identidad con rol
  `admin`/`root` (tabla `users.role`) autenticada con SU clave de
  recuperación. 5 intentos por IP y minuto, además de los límites per-IP
  globales.
- **Sesiones de panel separadas y cortas** (`admin_sessions`): token opaco
  de 256 bits (solo su hash en BD), expira en 1-8 h, revocable con logout o
  al quitar el rol. Independientes de las sesiones de la app.
- **Bootstrap del raíz**: `POST /{ruta}/api/bootstrap` exige el ADMIN_TOKEN
  del entorno Y la clave de recuperación, y solo funciona mientras no exista
  raíz. Después, el raíz crea otros admins desde el panel.
- **Auditoría con autor**: toda acción del panel registra `actor_id` en
  `moderation_actions` (quién hizo qué y cuándo).
- **Filtro de palabras anti-evasión**: las publicaciones y comentarios que
  contienen una palabra filtrada reciben un error interno GENÉRICO,
  indistinguible de un fallo real. El usuario no puede saber qué palabra lo
  activó ni que existe un filtro probando variaciones.
- **Anuncios**: `announcements` viaja dentro del feed (primera página); la
  app solo lee (sin permisos especiales).
