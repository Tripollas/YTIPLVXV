# Fun Fun endb

Página web con banner amarillo grande y sección **"Funacion"** donde cualquiera puede publicar, reaccionar (👍 / 👎) y comentar. Estilo brutalista inspirado en la cara sonriente: amarillo saturado + negro plano + sombras duras.

Ahora con **backend real**: Next.js 16 + Prisma + base de datos.

## Stack

- **Framework**: Next.js 16 (App Router) + TypeScript
- **Base de datos**: Prisma ORM (SQLite en desarrollo, Postgres en producción Vercel)
- **Auth admin**: JWT firmado con `jose` + cookie httpOnly + bcrypt para la contraseña
- **Identidad de usuarios anónimos**: cookies de larga duración (sin login)
- **Nombres anónimos auto-generados**: estilo `Anónimo-Curioso-Tigre-42`

## Características

- **Banner amarillo gigante** con el título "Fun Fun endb" y un smiley animado.
- **Sección "Funacion"** con feed de publicaciones reales (persistidas en BD).
- Cada publicación:
  - Autor + avatar con iniciales
  - Texto del mensaje
  - Botones de **👍 pulgar arriba** y **👎 pulgar abajo** con contadores reales
  - **Sección de comentarios** desplegable
- **Rol admin**: las publicaciones y los comentarios del admin aparecen siempre primero (con badge `ADMIN` y estilo destacado).
- **Login de admin** con contraseña + JWT en cookie httpOnly.
- **Moderación**: el admin puede borrar publicaciones y comentarios.
- **Nombre anónimo**: si el usuario no pone nombre, se le asigna uno aleatorio persistente (ej. `Anónimo-Valiente-Loro-7`).
- **100% responsive** (mobile + PC).
- Estética brutalista amarillo + negro con sombras duras.

## Estructura

```
src/
├── app/
│   ├── api/
│   │   ├── posts/
│   │   │   ├── route.ts                       # GET/POST publicaciones
│   │   │   └── [id]/
│   │   │       ├── route.ts                   # DELETE (solo admin)
│   │   │       ├── vote/route.ts              # POST votar
│   │   │       └── comments/
│   │   │           ├── route.ts               # GET/POST comentarios
│   │   │           └── [commentId]/route.ts   # DELETE (solo admin)
│   │   └── admin/
│   │       ├── login/route.ts                 # POST login
│   │       ├── logout/route.ts                # POST logout
│   │       └── me/route.ts                    # GET estado admin
│   ├── globals.css                            # Estilo brutalista
│   ├── layout.tsx
│   └── page.tsx                               # UI principal
├── lib/
│   ├── auth.ts                                # JWT + cookies
│   ├── db.ts                                  # Cliente Prisma
│   ├── identity.ts                            # Identidad anónima
│   └── name-generator.ts                      # Generador de nombres
└── prisma/
    └── schema.prisma                          # Post, Comment, Vote
```

## Cómo ejecutar en local

```bash
bun install
bun run db:push          # Crea las tablas en SQLite
bun run scripts/seed.ts  # Puebla con datos de ejemplo
bun run dev              # Inicia en http://localhost:3000
```

## Deploy en Vercel

### 1. Configurar variables de entorno en Vercel

En el dashboard de Vercel → Settings → Environment Variables, agrega:

| Variable | Valor |
|---|---|
| `DATABASE_URL` | La URL de tu Vercel Postgres (ver paso 2) |
| `ADMIN_PASSWORD` | Tu contraseña de admin (ej. `mi-clave-super-secreta`) |
| `ADMIN_JWT_SECRET` | Cadena aleatoria larga (ej. genera con `openssl rand -hex 32`) |

Opcional (más seguro): en lugar de `ADMIN_PASSWORD`, usa `ADMIN_PASSWORD_HASH` con un hash bcrypt:
```bash
node -e "console.log(require('bcryptjs').hashSync('tu-clave', 10))"
```

### 2. Crear base de datos Postgres en Vercel

1. En Vercel → Storage → Create Database → Postgres (free en plan Hobby).
2. Copia la `DATABASE_URL` que te da Vercel.
3. Pégala en las variables de entorno de Vercel.
4. **Importante**: cambia el `provider` en `prisma/schema.prisma` a `"postgresql"` antes de deployar:

```prisma
datasource db {
  provider = "postgresql"   // ← cambiar aquí
  url      = env("DATABASE_URL")
}
```

### 3. Deployar

```bash
# Importar el repo en vercel.com/new
# Vercel detecta Next.js automáticamente.
# Push al repo = deploy automático.
```

### 4. Inicializar la base de datos en producción

Después del primer deploy, corre el seed contra la BD de producción:

```bash
# Configura DATABASE_URL con la de Vercel Postgres temporalmente
DATABASE_URL="postgres://..." bun run scripts/seed.ts
```

O usa Vercel Postgres CLI.

## Contraseña de admin por defecto (dev)

```
funfun-admin-2026
```

Cámbiala en `.env` (`ADMIN_PASSWORD`) o en las variables de entorno de Vercel.

## API

| Método | Ruta | Descripción |
|---|---|---|
| `GET` | `/api/posts` | Lista todas las publicaciones |
| `POST` | `/api/posts` | Crea una publicación |
| `DELETE` | `/api/posts/[id]` | Elimina una publicación (solo admin) |
| `POST` | `/api/posts/[id]/vote` | Vota like/dislike (toggle) |
| `GET` | `/api/posts/[id]/comments` | Lista comentarios de una publicación |
| `POST` | `/api/posts/[id]/comments` | Agrega un comentario |
| `DELETE` | `/api/posts/[id]/comments/[commentId]` | Elimina comentario (solo admin) |
| `POST` | `/api/admin/login` | Inicia sesión de admin |
| `POST` | `/api/admin/logout` | Cierra sesión de admin |
| `GET` | `/api/admin/me` | Estado de la sesión admin |
















