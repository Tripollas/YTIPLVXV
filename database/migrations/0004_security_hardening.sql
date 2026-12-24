-- FUN FUN v0.1 · Migración 0004 — Endurecimiento anti-abuso (FUN SECURE R2)
--
-- 1. Vinculación de sesión a dispositivo: hash del id de dispositivo
--    (SHA-256(pepper, device_id)) en el usuario y su sesión. La IP solo se
--    guarda como último valor conocido para el ban en cascada y NUNCA en el
--    registro de auditoría ni en logs.
-- 2. Bans de red (CIDR) y de dispositivo con expiración.

ALTER TABLE users ADD COLUMN IF NOT EXISTS device_hash TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS last_device_hash TEXT;
ALTER TABLE users ADD COLUMN IF NOT EXISTS last_ip TEXT;

ALTER TABLE sessions ADD COLUMN IF NOT EXISTS device_hash TEXT;

-- Bans por red: CIDR IPv4 ("203.0.113.0/24") o IPv6 exacta ("2001:db8::1/128").
CREATE TABLE IF NOT EXISTS ip_bans (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    cidr       TEXT NOT NULL,
    reason     TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ,                -- NULL = permanente
    active     BOOLEAN NOT NULL DEFAULT TRUE
);
CREATE INDEX IF NOT EXISTS idx_ip_bans_active ON ip_bans (active) WHERE active;

-- Bans por dispositivo (hash; el id en claro nunca llega a la base de datos).
CREATE TABLE IF NOT EXISTS device_bans (
    device_hash TEXT PRIMARY KEY,
    reason      TEXT NOT NULL DEFAULT '',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ                -- NULL = permanente
);

-- El interruptor de emergencia y los bans de red/dispositivo se auditan.
ALTER TABLE moderation_actions DROP CONSTRAINT IF EXISTS moderation_actions_target_type_check;
ALTER TABLE moderation_actions ADD CONSTRAINT moderation_actions_target_type_check
    CHECK (target_type IN ('post', 'comment', 'user', 'report', 'server', 'ip_ban', 'device_ban'));
