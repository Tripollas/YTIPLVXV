# FUN OPS — endurecimiento de la plataforma (manual de operación)

La app y el servidor ya vienen endurecidos desde el código. Este documento
enumera las piezas que dependen de la PLATAFORMA (Render/PostgreSQL) y cómo
aplicarlas. Ordenadas por impacto.

## 1. TLS 1.3 en el borde

- El TLS lo termina Render (edge); por defecto acepta TLS 1.2 y 1.3.
- La app Android ya EXIGE TLS 1.3 en su cliente (`FunApi.kt`), por lo que el
  tráfico real de la app solo viaja por TLS 1.3 aunque el edge acepte más.
- Render (planes de pago) permite forzar TLS mínimo a nivel del servicio:
  Settings → Advanced → si está disponible, fijar TLS 1.3.

## 2. PostgreSQL con mínimos privilegios

- El Blueprint (`render.yaml`) ya crea la base con usuario dedicado
  (`funfun`), no superusuario: las migraciones usan ese usuario.
- No exponer la base a internet: en Render la base vive en la red interna
  del proyecto. NUNCA activar acceso externo.
- Rotación de credenciales: si `DATABASE_URL` se filtra, regenerarla en el
  panel y actualizar el env var del servicio web.

## 3. Backups automáticos de la base de datos

Render free NO incluye backups: hay que hacerlos manualmente (o con cron
externo). Procedimiento:

```bash
# Descargar backup (la URL está en el panel de Render → database → External URL)
PGPASSWORD="<password>" pg_dump --no-owner --no-privileges \
  -h <host> -U funfun -d funfun -Fc -f funfun-$(date +%F).dump
```

- Guardar 2+ copias fuera de Render (otra nube, disco local).
- Probar la restauración UNA VEZ al menos:
  `pg_restore --clean --if-exists -d "$TEST_DB" funfun-YYYY-MM-DD.dump`
- Recomendación: automatizar con un cron externo (GitHub Actions schedule
  o Cron-job.org) que ejecute el pg_dump y suba el resultado a un storage
  privado. Free tier de Render expira bases sin uso: el dump también sirve
  como migración.

## 4. Contenedor sin root y de solo lectura

- El Dockerfile YA corre como usuario `funfun` no-root (`USER funfun`).
- Render usa su propio runtime para contenedores; si se migra a VPS/K8s:
  - `read_only: true` en el filesystem + tmpfs en `/tmp`.
  - `cap_drop: [ALL]`, sin `--privileged`.
  - Firewall del host: solo 80/443 entrantes; SSH solo con llaves,
    `PasswordAuthentication no`.

## 5. Variable de entorno del interruptor de emergencia

- `FUNFUN_DISABLE_POSTS=1` en el panel de Render arranca el servidor con
  las publicaciones pausadas (para mantenimiento o si el servicio se cae
  por abuso).
- En vivo, sin reiniciar: `POST /v1/admin/killswitch` con ADMIN_TOKEN.
- `POW_DIFFICULTY_BITS`: subir a 20-24 durante un ataque activo hace que
  publicar cueste segundos incluso por app legítima (último recurso).

## 6. Cómo reaccionar ante un ataque (checklist)

1. Identifica el patrón: revisa los logs de Render (Status → Logs) y mira
   IPs repetidas o el contenido del spam.
2. `POST /v1/admin/killswitch {"enabled": true, "reason": "..."}` — pausa
   publicaciones y comentarios al instante (las lecturas siguen).
3. Banea la red del atacante: `POST /v1/admin/ipbans {"cidr": "a.b.c.d/32"}`.
4. Si usó un dispositivo conocido: `POST /v1/admin/devicebans` con su hash.
5. Reanuda: `{"enabled": false}`.
6. Si es un bot que fabrica identidades: los límites per-IP
   (`MUTATE_LIMIT_PER_IP_PER_MINUTE`) ya le cortan la ración; bájalo en el
   panel si hace falta.

## 7. Secretos

- `SECRET_PEPPER`: 32+ bytes aleatorios (openssl rand -hex 32). Si se rota,
  TODAS las sesiones y claves de recuperación quedan invalidadas (los
  usuarios tendrían que crear identidad nueva) — rotar solo ante fuga.
- `ADMIN_TOKEN`: token de moderación; úsalo solo desde tu máquina. Nunca
  en la app ni en el repo.
- Dependencias al día: Dependabot abre PRs semanales; `cargo audit` corre
  en CI (informativo).

## 8. Panel de administración (FUN GUARD R2)

### URL

`https://ytiplvxv.onrender.com/<ADMIN_PANEL_PATH>/` — por defecto la ruta es
larga y aleatoria, pero como este repositorio es público, fija una PROPIA en
Render (Environment → `ADMIN_PANEL_PATH`, mínimo 16 caracteres
alfanuméricos y guiones). Con eso el link deja de ser conocible.

### Cómo entrar (única credencial: el ADMIN_TOKEN)

1. Abre el panel: `https://ytiplvxv.onrender.com/<ADMIN_PANEL_PATH>/`.
2. Pega el `ADMIN_TOKEN` de Render (Environment) en el único campo y
   pulsa **Entrar**. No hay clave de recuperación ni bootstrap: el token
   ES el login. (Equivalente por curl:)
   ```bash
   curl -X POST https://ytiplvxv.onrender.com/<RUTA>/api/login \
     -H "Authorization: Bearer $ADMIN_TOKEN" -H "Content-Type: application/json" \
     -d '{}'
   ```
3. La sesión del panel dura 4 h (`ADMIN_SESSION_HOURS`). La identidad raíz
   de servicio ("FUNFUN Sistema") se crea sola la primera vez que entras;
   si nunca la cambias, todo sigue funcionando igual.

### Qué puedes hacer

- **Panel**: en línea, posts/5 min, posts/hora, cortes 429, sospechosos.
- **Reportes**: cola de moderación, borrar contenido, cambiar estado.
- **Suspensiones**: ban de identidad (revoca sesiones + cascada dispositivo/IP),
  bans de red CIDR y de dispositivo con expiración.
- **Anuncios**: tarjetas fijas al inicio del feed, con activado/desactivado
  y caducidad opcional.
- **Filtro**: palabras que rechazan publicaciones con un error genérico
  (el usuario ve "se ha producido un error al enviar tu funa").
- **Sistema**: interruptor de emergencia; el raíz además gestiona otros
  administradores (crear/quitar rol).

### Seguridad del panel

- Login: 5 intentos por IP y minuto + límites per-IP globales.
- Sesión corta (1-8 h, `ADMIN_SESSION_HOURS`), revocación al salir.
- Todo audita en `moderation_actions` con `actor_id`.
- El token de la app NO sirve en el panel y viceversa.
