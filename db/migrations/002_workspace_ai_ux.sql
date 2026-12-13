-- KokkaiIDE — Workspace Research Notebook, Persistent AI RAG, Activity History & UX Preferences
-- Auto-executed on first container init via /docker-entrypoint-initdb.d/002_workspace_ai_ux.sql
-- Safe to re-run (idempotent DDL). Preserved across data re-ingestion (--sync).

-- ---------------------------------------------------------------------------
-- 1. Workspace Research Projects (調査案件管理)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS workspace_projects (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    color       TEXT NOT NULL DEFAULT 'sky',
    archived    BOOLEAN NOT NULL DEFAULT FALSE,
    pinned      BOOLEAN NOT NULL DEFAULT FALSE,
    archived_at TIMESTAMPTZ,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_workspace_projects_archived_pinned
    ON workspace_projects (archived, pinned DESC, updated_at DESC);

INSERT INTO workspace_projects (id, name, description, color)
VALUES (
    'default',
    '一般調査ノート',
    'デフォルトの国政・予算・国会審議リサーチ案件',
    'sky'
)
ON CONFLICT (id) DO NOTHING;

-- ---------------------------------------------------------------------------
-- 2. Workspace Annotations & Highlights (リサーチノート・行ハイライト)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS workspace_annotations (
    id                   TEXT PRIMARY KEY,
    workspace_project_id TEXT NOT NULL REFERENCES workspace_projects(id) ON DELETE CASCADE,
    target_type          TEXT NOT NULL,
    target_id            TEXT NOT NULL,
    fiscal_year          INT,
    target_title         TEXT NOT NULL DEFAULT '',
    anchor_line          INT NOT NULL DEFAULT 1,
    quote_text           TEXT NOT NULL DEFAULT '',
    memo                 TEXT NOT NULL DEFAULT '',
    color                TEXT NOT NULL DEFAULT 'amber',
    tags                 TEXT[] NOT NULL DEFAULT '{}',
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_workspace_annotations_project
    ON workspace_annotations (workspace_project_id, updated_at DESC);

CREATE INDEX IF NOT EXISTS idx_workspace_annotations_target
    ON workspace_annotations (target_type, target_id, fiscal_year);

-- ---------------------------------------------------------------------------
-- 3. Persistent AI Provider Settings
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS ai_settings (
    id              TEXT PRIMARY KEY,
    active_provider TEXT NOT NULL DEFAULT 'local',
    active_model    TEXT NOT NULL DEFAULT 'grounded-rag-v1',
    base_url        TEXT NOT NULL DEFAULT '',
    temperature     DOUBLE PRECISION NOT NULL DEFAULT 0.2,
    thinking_mode   TEXT NOT NULL DEFAULT 'balanced',
    api_keys_enc    JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO ai_settings (id, active_provider, active_model, base_url, temperature, thinking_mode)
VALUES ('default', 'local', 'grounded-rag-v1', '', 0.2, 'balanced')
ON CONFLICT (id) DO NOTHING;

-- ---------------------------------------------------------------------------
-- 4. Persistent AI RAG Chat Sessions & Messages
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS ai_sessions (
    id                   TEXT PRIMARY KEY,
    workspace_project_id TEXT REFERENCES workspace_projects(id) ON DELETE SET NULL,
    title                TEXT NOT NULL,
    context_type         TEXT NOT NULL DEFAULT 'general',
    context_id           TEXT,
    fiscal_year          INT,
    archived             BOOLEAN NOT NULL DEFAULT FALSE,
    pinned               BOOLEAN NOT NULL DEFAULT FALSE,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_ai_sessions_pinned_updated
    ON ai_sessions (archived, pinned DESC, updated_at DESC);

CREATE INDEX IF NOT EXISTS idx_ai_sessions_project
    ON ai_sessions (workspace_project_id);

CREATE TABLE IF NOT EXISTS ai_messages (
    id              TEXT PRIMARY KEY,
    session_id      TEXT NOT NULL REFERENCES ai_sessions(id) ON DELETE CASCADE,
    role            TEXT NOT NULL,
    action          TEXT,
    content         TEXT NOT NULL,
    thinking_text   TEXT,
    thinking_steps  JSONB NOT NULL DEFAULT '[]'::jsonb,
    citations       JSONB NOT NULL DEFAULT '[]'::jsonb,
    provider_used   TEXT,
    model_used      TEXT,
    fallback_notice TEXT,
    latency_ms      INT NOT NULL DEFAULT 0,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_ai_messages_session_created
    ON ai_messages (session_id, created_at ASC);

-- ---------------------------------------------------------------------------
-- 5. Search & Navigation Activity History (検索・閲覧履歴)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS activity_history (
    id          BIGSERIAL PRIMARY KEY,
    kind        TEXT NOT NULL,
    title       TEXT NOT NULL DEFAULT '',
    query_text  TEXT,
    target_type TEXT,
    target_id   TEXT,
    fiscal_year INT,
    metadata    JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_activity_history_created
    ON activity_history (created_at DESC);

CREATE INDEX IF NOT EXISTS idx_activity_history_kind_created
    ON activity_history (kind, created_at DESC);

-- ---------------------------------------------------------------------------
-- 6. User Reading & IDE UX Preferences
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS user_preferences (
    id         TEXT PRIMARY KEY,
    prefs      JSONB NOT NULL DEFAULT '{}'::jsonb,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO user_preferences (id, prefs)
VALUES (
    'default',
    '{
      "theme": "dark",
      "layout_preset": "standard",
      "font_family": "sans",
      "font_size": 14,
      "line_height": 1.75,
      "default_fiscal_year": null,
      "show_entity_highlights": true,
      "active_workspace_project_id": "default"
    }'::jsonb
)
ON CONFLICT (id) DO NOTHING;
