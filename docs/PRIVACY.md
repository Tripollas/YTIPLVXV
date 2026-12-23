# Política de privacidad — FUN FUN v0.1

Versión corta, honesta y legible. FUN FUN está diseñada para recolectar lo
mínimo absoluto.

## Qué datos tratamos

| Dato | Por qué | Dónde |
|---|---|---|
| Identidad anónima generada (nombre público + UUID interno) | funcionar en el foro | PostgreSQL |
| Publicaciones y comentarios | son el contenido de la app | PostgreSQL |
| Votos | contadores reales del foro | PostgreSQL |
| Hash del token de sesión y de la clave de recuperación | autenticar y permitir restauración | PostgreSQL (solo hashes con pepper) |
| Token de sesión y clave de recuperación | sesión persistente y recuperación | Dispositivo, cifrados con Android Keystore |
| Preferencias (háptica, nombre) | configuración de la app | Dispositivo (DataStore) |
| Contador de usuarios conectados | el número que ves en FUNACIÓN | Memoria del servidor (ventana de 120 s, no persistido) |

## Qué NO recolectamos

- Correo, teléfono, nombre real o cualquier dato de registro.
- IP (no se guarda en base de datos ni en logs).
- Ubicación, IMEI, identificadores publicitarios o del dispositivo.
- Listas de apps instaladas ni ninguna inspección del sistema.

## Derechos

- **Borrado**: al eliminarse una identidad se revocan sus sesiones; el
  borrado completo/anonimización de sus contenidos está planificado como
  proceso de v0.2 (ver `docs/PROGRESS.md`). El contenido eliminado por el
  autor usa borrado lógico.
- **Publicaciones**: puedes eliminar y editar las tuyas desde la app.
- **Ningún dato se vende ni se comparte con terceros.** No hay publicidad.

## Contacto

El operador de la instancia del servidor es responsable del tratamiento.
Este repositorio no incluye datos personales de ningún usuario.
