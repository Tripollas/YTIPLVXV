-- FUN FUN v0.1 · Migración 0003 — Moderación, bloqueos e idempotencia

CREATE TABLE reports (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    reporter_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    target_type TEXT NOT NULL CHECK (target_type IN ('post', 'comment')),
    post_id     UUID REFERENCES posts(id) ON DELETE CASCADE,
    comment_id  UUID REFERENCES comments(id) ON DELETE CASCADE,
    reason      SMALLINT NOT NULL CHECK (reason BETWEEN 1 AND 5),
    status      TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open', 'reviewed', 'actioned', 'dismissed')),
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT report_target_present CHECK (
        (target_type = 'post'    AND post_id    IS NOT NULL AND comment_id IS NULL) OR
        (target_type = 'comment' AND comment_id IS NOT NULL AND post_id    IS NULL)
    )
);

-- Un reporte por usuario y contenido (evita spam de reportes).
CREATE UNIQUE INDEX idx_reports_unique_per_reporter
    ON reports (reporter_id, COALESCE(post_id, comment_id));
CREATE INDEX idx_reports_status ON reports (status, created_at);

CREATE TABLE user_blocks (
    blocker_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    blocked_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (blocker_id, blocked_id),
    CONSTRAINT no_self_block CHECK (blocker_id <> blocked_id)
);

-- Registro de auditoría de acciones administrativas (sin credenciales, sin IPs).
CREATE TABLE moderation_actions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    action      TEXT NOT NULL,   -- delete_post | delete_comment | ban_user | unban_user | set_report_status
    target_type TEXT NOT NULL CHECK (target_type IN ('post', 'comment', 'user', 'report')),
    target_id   UUID NOT NULL,
    reason      TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_moderation_actions_created ON moderation_actions (created_at DESC);

-- Suspensiones. banned_until NULL = permanente. active = vigente.
CREATE TABLE bans (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    reason       TEXT NOT NULL,
    banned_until TIMESTAMPTZ,
    active       BOOLEAN NOT NULL DEFAULT TRUE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_bans_user_active ON bans (user_id, active) WHERE active;

-- Idempotencia de operaciones repetibles (crear publicación / comentario tras reintentos de red).
CREATE TABLE idempotency_keys (
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    idem_key    TEXT NOT NULL,
    endpoint    TEXT NOT NULL,   -- 'posts' | 'comments'
    resource_id UUID NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, endpoint, idem_key)
);
