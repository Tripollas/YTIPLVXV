# scripts/ — Herramientas de desarrollo

## dev-check.sh

Verificación estática rápida sin compilar:

- Sintaxis YAML de `.github/workflows/ci.yml` y `render.yaml`.
- Balance de llaves/paréntesis en Rust y Kotlin (heurística).
- Coherencia básica: cada mensaje usado por el servidor y la app existe en `fun.proto`.
- Presencia de migraciones y de documentación obligatoria.

Uso: `bash scripts/dev-check.sh`

## Variables mínimas para arrancar el servidor en local

```bash
export DATABASE_URL=postgres://usuario:clave@localhost:5432/funfun
export SECRET_PEPPER=$(openssl rand -hex 32)
export ADMIN_TOKEN=$(openssl rand -hex 32)
cd server && cargo run
```
