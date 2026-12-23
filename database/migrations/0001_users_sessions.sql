-- FUN FUN v0.1 · Migración 0001 — Usuarios y sesiones
-- Esquema completamente nuevo. No depende de ningún esquema anterior.
-- No se almacena información personal innecesaria (sin correos, sin teléfonos,
-- sin IPs, sin identificadores de dispositivo).

CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE users (
    id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    display_name      TEXT NOT NULL,
    is_custom_name    BOOLEAN NOT NULL DEFAULT FALSE,
    recovery_key_hash TEXT NOT NULL,             -- HMAC-SHA256(pepper, clave); la clave en claro nunca se guarda
    status            TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'deleted')),
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_seen_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- Límite físico de la columna (los nombres generados pueden llegar a ~31
    -- caracteres). El límite de 24 para nombres PERSONALIZADOS se valida en
    -- el servidor, no aquí.
    CONSTRAINT display_name_len CHECK (char_length(display_name) BETWEEN 3 AND 40)
);

-- Nombres públicos únicos (impide suplantación por duplicado), comparación insensible a mayúsculas.
CREATE UNIQUE INDEX idx_users_display_name_lower ON users (LOWER(display_name));
CREATE INDEX idx_users_recovery ON users (recovery_key_hash);
CREATE INDEX idx_users_created_at ON users (created_at);

CREATE TABLE sessions (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash   TEXT NOT NULL,                  -- SHA-256(pepper, token); el token en claro nunca se guarda
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL,
    last_used_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    revoked_at   TIMESTAMPTZ                     -- rotación/revocación de sesiones
);

CREATE UNIQUE INDEX idx_sessions_token_hash ON sessions (token_hash);
CREATE INDEX idx_sessions_user_id ON sessions (user_id);
CREATE INDEX idx_sessions_expires_at ON sessions (expires_at);
