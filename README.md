# FUN FUN v0.1 — FOUNDATION

**Native Android · Brutalist Design · Funación R1 · Anonymous Identity R1 · Secure Protocol R1 · FUN Server R1**

**MENOS RUIDO. MÁS CONVERSACIÓN.** — **HECHO PARA PERSONAS, NO PARA ALGORITMOS.**

FUN FUN es una app social de solo texto: un foro global llamado **FUNACIÓN**
donde todo el mundo publica, vota y comenta con identidades anónimas.
Sin reels, sin historias, sin vídeos, sin publicidad, sin mensajes privados,
sin seguidores y sin algoritmos de recomendación.

---

## Qué hay en este repositorio

| Carpeta | Contenido |
|---|---|
| `android/` | App Android nativa (Kotlin + Jetpack Compose, MVVM) |
| `server/` | Servidor Rust (Axum + Tokio) con SQLx y PostgreSQL |
| `protocol/` | Definiciones compartidas de Protocol Buffers (`fun.proto`) |
| `database/` | Migraciones SQL versionadas + documentación del esquema |
| `docs/` | Arquitectura, seguridad, API, despliegue, pruebas y progreso |
| `scripts/` | Herramientas de desarrollo |
| `.github/workflows/` | CI: build Android, build/test Rust, lint, APK como artifact |

El proyecto anterior fue eliminado por completo mediante un commit versionado
(=`chore!: eliminar implementación legacy de main`) y su contenido está
preservado en la rama **`backup/legacy-funfun`**. No se reutilizó código,
interfaces, dependencias ni arquitectura.

## Stack

| Componente | Tecnología |
|---|---|
| App Android | Kotlin · Jetpack Compose · MVVM · minSdk 26 (Android 8) |
| Comunicación | Protocol Buffers (binario) + HTTPS · WebSockets |
| Servidor | Rust · Axum · Tokio |
| Base de datos | PostgreSQL · SQLx (consultas parametrizadas, migraciones versionadas) |
| Almacenamiento local | Room (caché del feed) · DataStore (preferencias) |
| Credenciales | Android Keystore vía EncryptedSharedPreferences |
| Ofuscación | R8 activado en release |
| CI | GitHub Actions (build, lint, tests, APK artifacts) |

## Arranque rápido (desarrollo)

### 1. PostgreSQL

```bash
createdb funfun            # o: docker run -e POSTGRES_PASSWORD=... postgres:16
```

### 2. Servidor

```bash
sudo apt-get install protobuf-compiler      # requisito de prost-build
export DATABASE_URL=postgres://usuario:clave@localhost:5432/funfun
export SECRET_PEPPER=$(openssl rand -hex 32)
export ADMIN_TOKEN=$(openssl rand -hex 32)
cd server
cargo run
# Migraciones aplicadas automáticamente. Health check: http://localhost:8080/healthz
```

Variables completas en `.env.example`.

### 3. App Android

```bash
cd android
gradle wrapper --gradle-version 8.7   # generar wrapper local (no se versiona)
./gradlew :app:assembleDebug
# El emulador apunta a http://10.0.2.2:8080 automáticamente (build debug)
```

La URL de producción se define en `android/app/build.gradle.kts`
(`API_BASE_URL`) — cámbiala a tu dominio de Render antes de compilar release.

## Diseño — FUN DESIGN R1

Neobrutalismo estricto: paleta `#FFDE00` / `#000000` / `#FFFFFF` / `#F1F1F1`,
bordes negros gruesos, sombras sólidas desplazadas, botones rectangulares que
se hunden, avatares cuadrados con iniciales y una mascota smiley animada
dibujada en Canvas. Cero degradados, cero glassmorphism, cero Material genérico.

## Seguridad

Resumen en `docs/SECURITY.md`. Puntos clave: tokens opacos hasheados con
pepper, sesiones rotables y revocables, migraciones con restricciones únicas,
votos transaccionales e idempotentes, límites de spam, moderación con token de
administración solo en el servidor, R8 en release y sin secretos en el APK.

## Despliegue

`docs/DEPLOY_RENDER.md` — Dockerfile optimizado + `render.yaml` listo para
conectar el repositorio (propietario autoriza el despliegue).

## Estado de v0.1

Ver `docs/PROGRESS.md` (qué está implementado) y `docs/TESTING.md`
(resultados reales de pruebas: qué se ejecutó y qué no).
