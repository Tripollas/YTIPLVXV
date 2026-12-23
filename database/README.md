# database/ — Esquema PostgreSQL de FUN FUN v0.1

Migraciones versionadas y reproducibles en `migrations/`, ejecutadas
automáticamente por el servidor al arrancar (`sqlx::migrate!`). Nunca se
destruyen datos durante la reconstrucción: el esquema es completamente nuevo
y no toca ninguna base de datos anterior.

## Relaciones entre tablas

```
users 1──N sessions          (una identidad puede tener varias sesiones; máx. una activa por dispositivo)
users 1──N posts             (autor de la publicación)
users 1──N comments          (autor del comentario)
posts 1──N comments          (comentarios de una publicación; comentarios tienen parent_id → comments, 1 nivel)
posts 1──N votes             (PK compuesta (post_id, user_id): un único voto activo por identidad)
users 1──N reports           (reporter_id; target = post o comment; único por reporter+target)
users N──N users             (user_blocks: blocker_id/blocked_id; PK compuesta)
users 1──N bans              (suspensiones temporales o permanentes)
users 1──N idempotency_keys  (reintentos seguros de crear posts/comentarios)
moderation_actions           (auditoría de acciones administrativas)
```

## Tablas

| Tabla | Propósito | Restricciones clave |
|---|---|---|
| `users` | Identidad anónima | `display_name` único (LOWER); 3-40 chars físicos (los generados llegan a ~31); los personalizados se validan a 3-24 en el servidor; `recovery_key_hash` |
| `sessions` | Sesiones con token opaco | `token_hash` único; `expires_at`; `revoked_at` para rotación |
| `posts` | Publicaciones del foro | contenido 1-2000; borrado lógico `deleted_at` |
| `comments` | Comentarios y respuestas | contenido 1-500; `parent_id` (1 nivel); borrado lógico |
| `votes` | Votos +/- | PK (post_id, user_id) impide votos duplicados incluso concurrentes |
| `reports` | Reportes de contenido | motivo 1-5; estado; único por (reporter, target) |
| `user_blocks` | Bloqueos entre identidades | PK compuesta; sin autobloqueo |
| `moderation_actions` | Auditoría de admin | acción + objetivo + motivo + fecha |
| `bans` | Suspensiones | `banned_until` NULL = permanente |
| `idempotency_keys` | Reintentos idempotentes | PK (user_id, endpoint, idem_key) |

## Privacidad

- No hay correos, teléfonos, IPs, IMEI ni identificadores publicitarios.
- Los tokens y las claves de recuperación solo se guardan **hasheados** con
  pepper del servidor (`SECRET_PEPPER`).
- La presencia es en memoria (ventana de 120 s); no se persiste.
- Los logs no contienen IPs ni contenido de mensajes.
