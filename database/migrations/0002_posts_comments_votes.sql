-- FUN FUN v0.1 · Migración 0002 — Publicaciones, comentarios y votos

CREATE TABLE posts (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    author_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    content       TEXT NOT NULL,
    upvotes       INTEGER NOT NULL DEFAULT 0,
    downvotes     INTEGER NOT NULL DEFAULT 0,
    comment_count INTEGER NOT NULL DEFAULT 0,
    edited_at     TIMESTAMPTZ,          -- NULL = no editada
    deleted_at    TIMESTAMPTZ,          -- borrado lógico (nunca físico para comentarios)
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT post_content_len CHECK (char_length(content) BETWEEN 1 AND 2000)
);

-- Feed cronológico con paginación por cursor: índice parcial sobre contenido vivo.
CREATE INDEX idx_posts_feed ON posts (created_at DESC, id DESC) WHERE deleted_at IS NULL;
CREATE INDEX idx_posts_author ON posts (author_id) WHERE deleted_at IS NULL;

CREATE TABLE comments (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    post_id    UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    parent_id  UUID REFERENCES comments(id) ON DELETE CASCADE,  -- respuestas (1 nivel)
    author_id  UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    content    TEXT NOT NULL,
    deleted_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT comment_content_len CHECK (char_length(content) BETWEEN 1 AND 500)
);

CREATE INDEX idx_comments_post ON comments (post_id, created_at);
CREATE INDEX idx_comments_author ON comments (author_id);

-- Un único voto activo por identidad y publicación, garantizado por la PK compuesta.
CREATE TABLE votes (
    post_id    UUID NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    user_id    UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    value      SMALLINT NOT NULL CHECK (value IN (-1, 1)),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (post_id, user_id)
);

CREATE INDEX idx_votes_user ON votes (user_id);
