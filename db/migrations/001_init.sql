-- KokkaiIDE — PostgreSQL 17 + PGroonga 4 Initial Schema
-- Auto-executed on first container init via /docker-entrypoint-initdb.d/001_init.sql
-- Safe to re-run (idempotent DDL).
--
-- Monetary convention:
--   All monetary BIGINT columns across rs_projects, rs_expenditures,
--   rs_expenditure_links, and mof_budgets are stored in Japanese Yen (円).
--   (e.g., 1億円 = 100,000,000, 1百万円 = 1,000,000, 1千円 = 1,000)

CREATE EXTENSION IF NOT EXISTS pgroonga;

-- ---------------------------------------------------------------------------
-- 1. Metadata & Ingest Watermarks
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS index_meta (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- 2. RSシステム 行政事業レビュー事業 (年度別・事業IDで一意化し政策重複計上を防止)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS rs_projects (
    fiscal_year           INT NOT NULL,
    project_id            TEXT NOT NULL,
    ministry              TEXT NOT NULL DEFAULT '',
    bureau                TEXT NOT NULL DEFAULT '',
    division              TEXT NOT NULL DEFAULT '',
    project_name          TEXT NOT NULL,
    start_year            INT,
    end_year              INT,
    summary               TEXT NOT NULL DEFAULT '',
    purpose               TEXT NOT NULL DEFAULT '',
    current_issue         TEXT NOT NULL DEFAULT '',
    budget_year           INT,
    initial_budget        BIGINT NOT NULL DEFAULT 0,
    supplementary_budget  BIGINT NOT NULL DEFAULT 0,
    carryover             BIGINT NOT NULL DEFAULT 0,
    reserve_fund          BIGINT NOT NULL DEFAULT 0,
    total_budget          BIGINT NOT NULL DEFAULT 0,
    execution_amount      BIGINT NOT NULL DEFAULT 0,
    execution_rate        DOUBLE PRECISION,
    next_year_request     BIGINT NOT NULL DEFAULT 0,
    is_fund               BOOLEAN NOT NULL DEFAULT FALSE,
    account_category      TEXT NOT NULL DEFAULT '',
    implementation_method TEXT NOT NULL DEFAULT '',
    related_laws_json     JSONB NOT NULL DEFAULT '[]'::jsonb,
    policy_tags_json      JSONB NOT NULL DEFAULT '[]'::jsonb,
    raw_json              JSONB NOT NULL DEFAULT '{}'::jsonb,
    PRIMARY KEY (fiscal_year, project_id)
);

CREATE INDEX IF NOT EXISTS idx_rs_projects_project_id
    ON rs_projects (project_id, fiscal_year DESC);

CREATE INDEX IF NOT EXISTS idx_rs_projects_ministry
    ON rs_projects (fiscal_year, ministry, bureau);

CREATE INDEX IF NOT EXISTS idx_rs_projects_is_fund
    ON rs_projects (fiscal_year, is_fund) WHERE is_fund = TRUE;

CREATE INDEX IF NOT EXISTS idx_rs_projects_total_budget
    ON rs_projects (fiscal_year, total_budget DESC);

CREATE INDEX IF NOT EXISTS idx_rs_projects_execution_rate
    ON rs_projects (fiscal_year, execution_rate) WHERE execution_rate IS NOT NULL;

CREATE INDEX IF NOT EXISTS idx_rs_projects_pgroonga
    ON rs_projects USING pgroonga (project_name, ministry, bureau, division, summary, purpose);

-- ---------------------------------------------------------------------------
-- 3. RSシステム 支出先・契約情報 (5-1)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS rs_expenditures (
    id                 BIGSERIAL PRIMARY KEY,
    fiscal_year        INT NOT NULL,
    project_id         TEXT NOT NULL,
    block_id           TEXT NOT NULL DEFAULT '',
    block_name         TEXT NOT NULL DEFAULT '',
    recipient_name     TEXT NOT NULL DEFAULT '',
    corporate_number   TEXT NOT NULL DEFAULT '',
    location           TEXT NOT NULL DEFAULT '',
    amount             BIGINT NOT NULL DEFAULT 0,
    block_total_amount BIGINT NOT NULL DEFAULT 0,
    contract_method    TEXT NOT NULL DEFAULT '',
    bidder_count       INT,
    is_single_bid      BOOLEAN NOT NULL DEFAULT FALSE,
    expense_category   TEXT NOT NULL DEFAULT '',
    purpose            TEXT NOT NULL DEFAULT '',
    is_other_recipient BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_project
    ON rs_expenditures (fiscal_year, project_id);

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_project_block
    ON rs_expenditures (fiscal_year, project_id, block_id);

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_corp
    ON rs_expenditures (corporate_number) WHERE corporate_number <> '';

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_corp_fy
    ON rs_expenditures (corporate_number, fiscal_year) WHERE corporate_number <> '';

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_amount
    ON rs_expenditures (fiscal_year, amount DESC);

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_single_bid
    ON rs_expenditures (fiscal_year, is_single_bid) WHERE is_single_bid = TRUE;

CREATE INDEX IF NOT EXISTS idx_rs_expenditures_pgroonga
    ON rs_expenditures USING pgroonga (recipient_name, corporate_number, block_name, expense_category, purpose);

-- ---------------------------------------------------------------------------
-- 4. RSシステム 支出ブロックのつながり (5-2 — Money Call Graph)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS rs_expenditure_links (
    id              BIGSERIAL PRIMARY KEY,
    fiscal_year     INT NOT NULL,
    project_id      TEXT NOT NULL,
    from_block_id   TEXT NOT NULL DEFAULT '',
    from_block_name TEXT NOT NULL DEFAULT '',
    to_block_id     TEXT NOT NULL DEFAULT '',
    to_block_name   TEXT NOT NULL DEFAULT '',
    amount          BIGINT NOT NULL DEFAULT 0,
    flow_type       TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_rs_exp_links_project
    ON rs_expenditure_links (fiscal_year, project_id);

CREATE INDEX IF NOT EXISTS idx_rs_exp_links_from_to
    ON rs_expenditure_links (fiscal_year, project_id, from_block_id, to_block_id);

-- ---------------------------------------------------------------------------
-- 5. RSシステム 成果目標・活動指標・実績 (3-1 / 3-2 KPI)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS rs_kpis (
    id               BIGSERIAL PRIMARY KEY,
    fiscal_year      INT NOT NULL,
    project_id       TEXT NOT NULL,
    kpi_type         TEXT NOT NULL DEFAULT '',
    indicator_name   TEXT NOT NULL DEFAULT '',
    unit             TEXT NOT NULL DEFAULT '',
    target_year      INT,
    target_value     TEXT NOT NULL DEFAULT '',
    actual_value     TEXT NOT NULL DEFAULT '',
    achievement_rate DOUBLE PRECISION,
    note             TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_rs_kpis_project
    ON rs_kpis (fiscal_year, project_id);

CREATE INDEX IF NOT EXISTS idx_rs_kpis_type
    ON rs_kpis (kpi_type);

-- ---------------------------------------------------------------------------
-- 6. 財務省 予算書データベース科目 (一般会計・特別会計・政府関係機関)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS mof_budgets (
    id           BIGSERIAL PRIMARY KEY,
    fiscal_year  INT NOT NULL,
    budget_type  TEXT NOT NULL DEFAULT '当初予算',
    account_type TEXT NOT NULL DEFAULT '一般会計',
    account_name TEXT NOT NULL DEFAULT '',
    ministry     TEXT NOT NULL DEFAULT '',
    organization TEXT NOT NULL DEFAULT '',
    item_code    TEXT NOT NULL DEFAULT '',
    item_name    TEXT NOT NULL DEFAULT '',
    subitem_name TEXT NOT NULL DEFAULT '',
    amount       BIGINT NOT NULL DEFAULT 0,
    prev_amount  BIGINT NOT NULL DEFAULT 0,
    diff_amount  BIGINT GENERATED ALWAYS AS (amount - prev_amount) STORED,
    note         TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_mof_budgets_fy_ministry
    ON mof_budgets (fiscal_year, account_type, ministry, organization);

CREATE INDEX IF NOT EXISTS idx_mof_budgets_budget_type
    ON mof_budgets (fiscal_year, budget_type, account_type);

CREATE INDEX IF NOT EXISTS idx_mof_budgets_amount
    ON mof_budgets (fiscal_year, amount DESC);

CREATE INDEX IF NOT EXISTS idx_mof_budgets_pgroonga
    ON mof_budgets USING pgroonga (ministry, organization, item_name, subitem_name, account_name, note);

-- ---------------------------------------------------------------------------
-- 7. 国会会議録 会議メタデータ & 発言本文 (NDL 国会会議録検索システム API)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS diet_meetings (
    issue_id       TEXT PRIMARY KEY,
    session_number INT NOT NULL,
    house          TEXT NOT NULL,
    meeting_name   TEXT NOT NULL,
    issue_number   TEXT NOT NULL DEFAULT '',
    meeting_date   TEXT NOT NULL DEFAULT '',
    closing        BOOLEAN NOT NULL DEFAULT FALSE,
    speech_count   INT NOT NULL DEFAULT 0,
    meeting_url    TEXT NOT NULL DEFAULT '',
    pdf_url        TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_diet_meetings_session
    ON diet_meetings (session_number DESC, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_meetings_house_date
    ON diet_meetings (house, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_meetings_name_date
    ON diet_meetings (meeting_name, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_meetings_date
    ON diet_meetings (meeting_date DESC);

CREATE TABLE IF NOT EXISTS diet_speeches (
    speech_id           TEXT PRIMARY KEY,
    issue_id            TEXT NOT NULL,
    session_number      INT NOT NULL,
    house               TEXT NOT NULL,
    meeting_name        TEXT NOT NULL,
    meeting_date        TEXT NOT NULL DEFAULT '',
    speech_order        INT NOT NULL DEFAULT 0,
    speaker             TEXT NOT NULL DEFAULT '',
    speaker_yomi        TEXT NOT NULL DEFAULT '',
    speaker_group       TEXT NOT NULL DEFAULT '',
    speaker_position    TEXT NOT NULL DEFAULT '',
    speaker_role        TEXT NOT NULL DEFAULT '',
    speech_text         TEXT NOT NULL DEFAULT '',
    speech_url          TEXT NOT NULL DEFAULT '',
    extracted_refs_json JSONB NOT NULL DEFAULT '[]'::jsonb
);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_issue_order
    ON diet_speeches (issue_id, speech_order ASC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_session_date
    ON diet_speeches (session_number DESC, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_house_date
    ON diet_speeches (house, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_meeting_date
    ON diet_speeches (meeting_name, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_speaker
    ON diet_speeches (speaker, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_group
    ON diet_speeches (speaker_group, meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_date
    ON diet_speeches (meeting_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_speeches_pgroonga
    ON diet_speeches USING pgroonga (speaker, speaker_group, speaker_position, meeting_name, speech_text);

-- ---------------------------------------------------------------------------
-- 8. 質問主意書・答弁書 (衆議院・参議院)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS diet_questions (
    question_id     TEXT PRIMARY KEY,
    session_number  INT NOT NULL,
    house           TEXT NOT NULL,
    question_number INT NOT NULL DEFAULT 0,
    title           TEXT NOT NULL,
    submitter       TEXT NOT NULL DEFAULT '',
    submitter_group TEXT NOT NULL DEFAULT '',
    submitted_date  TEXT NOT NULL DEFAULT '',
    answered_date   TEXT NOT NULL DEFAULT '',
    question_text   TEXT NOT NULL DEFAULT '',
    answer_text     TEXT NOT NULL DEFAULT '',
    source_url      TEXT NOT NULL DEFAULT '',
    answer_url      TEXT NOT NULL DEFAULT ''
);

CREATE INDEX IF NOT EXISTS idx_diet_questions_session
    ON diet_questions (session_number DESC, house, question_number ASC);

CREATE INDEX IF NOT EXISTS idx_diet_questions_dates
    ON diet_questions (submitted_date DESC);

CREATE INDEX IF NOT EXISTS idx_diet_questions_pgroonga
    ON diet_questions USING pgroonga (title, submitter, question_text, answer_text);

-- ---------------------------------------------------------------------------
-- 9. 双方向クロスリファレンス (発言 ⇄ 行政事業 / 法人番号 / 法令 / 過去答弁)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS cross_references (
    id          BIGSERIAL PRIMARY KEY,
    source_type TEXT NOT NULL,
    source_id   TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id   TEXT NOT NULL,
    fiscal_year INT,
    ref_label   TEXT NOT NULL DEFAULT '',
    snippet     TEXT NOT NULL DEFAULT '',
    confidence  DOUBLE PRECISION NOT NULL DEFAULT 1.0
);

CREATE INDEX IF NOT EXISTS idx_cross_refs_source
    ON cross_references (source_type, source_id);

CREATE INDEX IF NOT EXISTS idx_cross_refs_target
    ON cross_references (target_type, target_id);

CREATE INDEX IF NOT EXISTS idx_cross_refs_pair
    ON cross_references (source_type, target_type, target_id);

-- ---------------------------------------------------------------------------
-- 10. 財政・行政健全性 Linter 診断結果 (問題パネル)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS diagnostics (
    id           TEXT PRIMARY KEY,
    rule_code    TEXT NOT NULL,
    rule_label   TEXT NOT NULL DEFAULT '',
    severity     TEXT NOT NULL,
    target_type  TEXT NOT NULL,
    target_id    TEXT NOT NULL,
    fiscal_year  INT NOT NULL DEFAULT 0,
    ministry     TEXT NOT NULL DEFAULT '',
    project_name TEXT NOT NULL DEFAULT '',
    title        TEXT NOT NULL,
    detail       TEXT NOT NULL DEFAULT '',
    metrics_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_diagnostics_rule_severity
    ON diagnostics (rule_code, severity);

CREATE INDEX IF NOT EXISTS idx_diagnostics_target
    ON diagnostics (target_type, target_id, fiscal_year);

CREATE INDEX IF NOT EXISTS idx_diagnostics_ministry_fy
    ON diagnostics (fiscal_year, ministry, severity);

CREATE INDEX IF NOT EXISTS idx_diagnostics_pgroonga
    ON diagnostics USING pgroonga (title, detail, ministry, project_name);
