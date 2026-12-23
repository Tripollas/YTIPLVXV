# Despliegue del servidor FUN FUN en Render

El blueprint `render.yaml` está listo en la raíz. **Ningún despliegue se hace
sin autorización del propietario**: estos pasos los ejecuta él desde su cuenta.

## Paso a paso

1. **PostgreSQL**: en Render, `render.yaml` ya define una base gestionada
   (`funfun-db`, plan free). Nota: el plan gratuito de Render expira a los 30
   días; para producción dura conviene un plan de pago (decisión del propietario).
   Alternativa: crear la base manualmente y usar su *Internal Database URL*.

2. **Servicio web**: New + → Blueprint → conectar este repositorio. Render
   usará `server/Dockerfile` (multi-stage, compilación release, imagen mínima
   Debian + binario). `PORT` y `DATABASE_URL` se inyectan automáticamente.

3. **Variables de entorno obligatorias** (Render → Environment):

   | Variable | Valor |
   |---|---|
   | `SECRET_PEPPER` | `openssl rand -hex 32` (Render la genera si usas el blueprint) |
   | `ADMIN_TOKEN` | `openssl rand -hex 32` — **sin valor por defecto; el propietario lo define** |
   | `RUST_LOG` | `funfun_server=info,tower_http=info` |

4. **Health check**: `/healthz` (ya configurado en el blueprint).

5. **Migraciones**: se aplican automáticamente al arrancar el binario
   (`sqlx::migrate!` con bloqueo de migración concurrente). No hay paso manual.

6. **HTTPS**: Render proporciona TLS terminado en `*.onrender.com`. La app
   debe apuntar a esa URL (`API_BASE_URL` en `android/app/build.gradle.kts`).

7. **Dominio propio** (opcional): Render → Settings → Custom Domain; el
   certificado lo gestiona Render.

## Verificar el despliegue

```bash
curl https://TU-SERVICIO.onrender.com/healthz          # → ok
curl -H "X-Fun-Protocol: 1" https://TU-SERVICIO.onrender.com/v1/presence  # → protobuf con contador
```

Logs: Render → Logs (estructurados, sin IPs ni cuerpos).

## Rotación de secretos

- `SECRET_PEPPER`: rotarla invalida TODAS las sesiones y claves de
  recuperación (fuerza nuevo onboarding). Hacerlo solo en emergencia.
- `ADMIN_TOKEN`: puede rotarse en caliente (Render → Environment → redeploy).

## Apagado controlado

El binario captura SIGTERM (Render lo envía en cada redeploy) y drena las
conexiones activas antes de salir.
