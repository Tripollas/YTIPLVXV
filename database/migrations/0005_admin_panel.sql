-- FUN FUN v0.1 · Migración 0005 — Panel de administración (FUN GUARD R2)
--
-- 1. Rol de administrador en usuarios ('root' puede crear otros admins).
-- 2. Sesiones de panel separadas, con expiración corta (1-8 h) y revocables.
-- 3. Anuncios oficiales que el servidor inyecta en el feed.
-- 4. Filtro de palabras: el rechazo es un error genérico (anti-evasión).
-- 5. Auditoría con autor: cada acción del panel registra quién la hizo.

ALTER TABLE users ADD COLUMN IF NOT EXISTS role TEXT NOT NULL DEFAULT 'user'
    CHECK (role IN ('user', 'admin', 'root'));
CREATE INDEX IF NOT EXISTS idx_users_role ON users (role) WHERE role <> 'user';

-- Sesiones del panel: tokens opacos con hash, vida corta y revocación.
CREATE TABLE IF NOT EXISTS admin_sessions (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    admin_user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash    TEXT NOT NULL,              -- SHA-256(pepper, token)
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at    TIMESTAMPTZ NOT NULL,      -- expiración corta (1-8 h)
    revoked_at    TIMESTAMPTZ
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_admin_sessions_token ON admin_sessions (token_hash);
CREATE INDEX IF NOT EXISTS idx_admin_sessions_expiry ON admin_sessions (expires_at);

-- Anuncios oficiales: tarjetas fijas al inicio del feed (solo lectura).
CREATE TABLE IF NOT EXISTS announcements (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    text       TEXT NOT NULL,
    active     BOOLEAN NOT NULL DEFAULT TRUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ,                  -- NULL = sin caducidad
    created_by UUID REFERENCES users(id) ON DELETE SET NULL
);
CREATE INDEX IF NOT EXISTS idx_announcements_active ON announcements (active, created_at);

-- Filtro de palabras (comparación de subcadena, minúsculas).
CREATE TABLE IF NOT EXISTS word_filter (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    word       TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    added_by   UUID REFERENCES users(id) ON DELETE SET NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_word_filter_word ON word_filter (word);

-- La auditoría ahora registra quién actuó (NULL = ADMIN_TOKEN vía /v1/admin).
ALTER TABLE moderation_actions ADD COLUMN IF NOT EXISTS actor_id UUID REFERENCES users(id);

ALTER TABLE moderation_actions DROP CONSTRAINT IF EXISTS moderation_actions_target_type_check;
ALTER TABLE moderation_actions ADD CONSTRAINT moderation_actions_target_type_check
    CHECK (target_type IN ('post', 'comment', 'user', 'report', 'server', 'ip_ban',
                           'device_ban', 'announcement', 'word_filter', 'admin', 'panel'));
