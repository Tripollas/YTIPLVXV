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
- Certificate pinning: NO activado deliberadamente. Sin un mecanismo de
  rotación y recuperación (p. ej. endpoints con respaldo y ventanas de
  actualización), el pinning puede bloquear a usuarios legítimos. Documentado
  como decisión explícita; HTTPS con validación estándar de certificados.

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
