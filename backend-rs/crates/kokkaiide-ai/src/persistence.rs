//! PostgreSQL persistence for `ai_settings`, `ai_sessions`, and `ai_messages`.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use kokkaiide_models::{
    validate_provider_base_url, AiCitation, AiMessage, AiSessionCreateRequest, AiSessionSummary,
    AiSessionUpdateRequest, AiSettingsResponse, AiSettingsUpdateRequest, AiThinkingStep, AppError,
    AppResult,
};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};
use uuid::Uuid;

use crate::crypto::{decrypt_secret, encrypt_secret};

pub const DEFAULT_SETTINGS_ID: &str = "default";

#[derive(Debug, Clone)]
pub struct StoredAiSettings {
    pub active_provider: String,
    pub active_model: String,
    pub base_url: String,
    pub temperature: f64,
    pub thinking_mode: String,
    pub api_keys_enc: HashMap<String, String>,
}

impl Default for StoredAiSettings {
    fn default() -> Self {
        Self {
            active_provider: "local".to_string(),
            active_model: "grounded-rag-v1".to_string(),
            base_url: String::new(),
            temperature: 0.2,
            thinking_mode: "balanced".to_string(),
            api_keys_enc: HashMap::new(),
        }
    }
}

impl StoredAiSettings {
    pub fn configured_providers(&self) -> Vec<String> {
        let mut out = vec!["local".to_string()];
        for prov in ["ollama", "openai", "gemini", "anthropic"] {
            if prov == "ollama" {
                if self.active_provider == "ollama" && !self.base_url.is_empty() {
                    out.push("ollama".to_string());
                }
            } else if self
                .api_keys_enc
                .get(prov)
                .is_some_and(|v| !v.trim().is_empty())
            {
                out.push(prov.to_string());
            }
        }
        out
    }

    pub fn to_sanitized_response(&self) -> AiSettingsResponse {
        AiSettingsResponse {
            active_provider: self.active_provider.clone(),
            active_model: self.active_model.clone(),
            base_url: self.base_url.clone(),
            temperature: self.temperature,
            thinking_mode: self.thinking_mode.clone(),
            configured_providers: self.configured_providers(),
        }
    }

    pub fn decrypted_api_key(&self, provider: &str) -> Option<String> {
        let enc = self.api_keys_enc.get(provider)?.trim();
        if enc.is_empty() {
            return None;
        }
        decrypt_secret(enc).ok().filter(|s| !s.trim().is_empty())
    }
}

pub fn default_model_for_provider(provider: &str) -> &'static str {
    match provider {
        "ollama" => "qwen2.5:14b",
        "openai" => "gpt-4o-mini",
        "gemini" => "gemini-2.5-flash",
        "anthropic" => "claude-sonnet-4-5",
        _ => "grounded-rag-v1",
    }
}

pub fn default_base_url_for_provider(provider: &str) -> &'static str {
    match provider {
        "ollama" => "http://127.0.0.1:11434",
        "openai" => "https://api.openai.com/v1",
        "gemini" => "https://generativelanguage.googleapis.com",
        "anthropic" => "https://api.anthropic.com",
        _ => "",
    }
}

pub async fn load_ai_settings(pool: &PgPool) -> AppResult<StoredAiSettings> {
    let row = sqlx::query(
        "SELECT active_provider, active_model, base_url, temperature, thinking_mode, api_keys_enc FROM ai_settings WHERE id = $1",
    )
    .bind(DEFAULT_SETTINGS_ID)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load ai_settings: {e}")))?;

    let Some(r) = row else {
        return Ok(StoredAiSettings::default());
    };

    let keys_val: Value = r
        .try_get("api_keys_enc")
        .unwrap_or_else(|_| Value::Object(Default::default()));
    let mut api_keys_enc = HashMap::new();
    if let Value::Object(map) = keys_val {
        for (k, v) in map {
            if let Some(s) = v.as_str() {
                api_keys_enc.insert(k, s.to_string());
            }
        }
    }

    Ok(StoredAiSettings {
        active_provider: r
            .try_get("active_provider")
            .unwrap_or_else(|_| "local".to_string()),
        active_model: r
            .try_get("active_model")
            .unwrap_or_else(|_| "grounded-rag-v1".to_string()),
        base_url: r.try_get("base_url").unwrap_or_default(),
        temperature: r.try_get("temperature").unwrap_or(0.2),
        thinking_mode: r
            .try_get("thinking_mode")
            .unwrap_or_else(|_| "balanced".to_string()),
        api_keys_enc,
    })
}

pub async fn save_ai_settings(
    pool: &PgPool,
    req: &AiSettingsUpdateRequest,
) -> AppResult<StoredAiSettings> {
    let mut current = load_ai_settings(pool).await?;

    if let Some(prov) = req.active_provider.as_deref().map(str::trim) {
        if !matches!(prov, "local" | "ollama" | "openai" | "gemini" | "anthropic") {
            return Err(AppError::BadRequest(format!("Unsupported provider: {prov}")));
        }
        if current.active_provider != prov {
            current.active_provider = prov.to_string();
            if req.active_model.is_none() {
                current.active_model = default_model_for_provider(prov).to_string();
            }
            if req.base_url.is_none() {
                current.base_url = default_base_url_for_provider(prov).to_string();
            }
        }
    }

    if let Some(model) = req.active_model.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        current.active_model = model.to_string();
    }

    if let Some(url_raw) = req.base_url.as_deref() {
        current.base_url = validate_provider_base_url(url_raw)?;
    }

    if let Some(temp) = req.temperature {
        current.temperature = temp.clamp(0.0, 2.0);
    }

    if let Some(tm) = req.thinking_mode.as_deref().map(str::trim) {
        if matches!(tm, "fast" | "balanced" | "deep") {
            current.thinking_mode = tm.to_string();
        }
    }

    if let (Some(key_prov), Some(raw_key)) = (
        req.api_key_provider.as_deref().map(str::trim),
        req.api_key.as_deref(),
    ) {
        if matches!(key_prov, "openai" | "gemini" | "anthropic" | "ollama") {
            let trimmed = raw_key.trim().trim_matches('"').trim_matches('\'');
            if trimmed.is_empty() {
                current.api_keys_enc.remove(key_prov);
            } else {
                let enc = encrypt_secret(trimmed).map_err(AppError::Internal)?;
                current.api_keys_enc.insert(key_prov.to_string(), enc);
            }
        }
    }

    let keys_json = json!(current.api_keys_enc);
    sqlx::query(
        r#"
        INSERT INTO ai_settings (id, active_provider, active_model, base_url, temperature, thinking_mode, api_keys_enc, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, now())
        ON CONFLICT (id) DO UPDATE SET
            active_provider = EXCLUDED.active_provider,
            active_model = EXCLUDED.active_model,
            base_url = EXCLUDED.base_url,
            temperature = EXCLUDED.temperature,
            thinking_mode = EXCLUDED.thinking_mode,
            api_keys_enc = EXCLUDED.api_keys_enc,
            updated_at = now()
        "#,
    )
    .bind(DEFAULT_SETTINGS_ID)
    .bind(&current.active_provider)
    .bind(&current.active_model)
    .bind(&current.base_url)
    .bind(current.temperature)
    .bind(&current.thinking_mode)
    .bind(&keys_json)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to save ai_settings: {e}")))?;

    Ok(current)
}

// ---------------------------------------------------------------------------
// Chat Sessions & Messages
// ---------------------------------------------------------------------------

fn fmt_ts(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn row_to_session(r: &sqlx::postgres::PgRow) -> AiSessionSummary {
    let created: DateTime<Utc> = r.try_get("created_at").unwrap_or_else(|_| Utc::now());
    let updated: DateTime<Utc> = r.try_get("updated_at").unwrap_or_else(|_| Utc::now());
    AiSessionSummary {
        id: r.try_get("id").unwrap_or_default(),
        workspace_project_id: r.try_get("workspace_project_id").ok().flatten(),
        title: r.try_get("title").unwrap_or_default(),
        context_type: r
            .try_get("context_type")
            .unwrap_or_else(|_| "general".to_string()),
        context_id: r.try_get("context_id").ok().flatten(),
        fiscal_year: r.try_get("fiscal_year").ok().flatten(),
        archived: r.try_get("archived").unwrap_or(false),
        pinned: r.try_get("pinned").unwrap_or(false),
        message_count: r.try_get("message_count").unwrap_or(0),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

fn row_to_message(r: &sqlx::postgres::PgRow) -> AiMessage {
    let created: DateTime<Utc> = r.try_get("created_at").unwrap_or_else(|_| Utc::now());
    let steps_val: Value = r
        .try_get("thinking_steps")
        .unwrap_or(Value::Array(Vec::new()));
    let cits_val: Value = r.try_get("citations").unwrap_or(Value::Array(Vec::new()));
    let thinking_steps: Vec<AiThinkingStep> =
        serde_json::from_value(steps_val).unwrap_or_default();
    let citations: Vec<AiCitation> = serde_json::from_value(cits_val).unwrap_or_default();

    AiMessage {
        id: r.try_get("id").unwrap_or_default(),
        session_id: r.try_get("session_id").unwrap_or_default(),
        role: r.try_get("role").unwrap_or_default(),
        action: r.try_get("action").ok().flatten(),
        content: r.try_get("content").unwrap_or_default(),
        thinking_text: r.try_get("thinking_text").ok().flatten(),
        thinking_steps,
        citations,
        provider_used: r.try_get("provider_used").ok().flatten(),
        model_used: r.try_get("model_used").ok().flatten(),
        fallback_notice: r.try_get("fallback_notice").ok().flatten(),
        latency_ms: r.try_get("latency_ms").unwrap_or(0),
        created_at: fmt_ts(created),
    }
}

pub async fn list_sessions(
    pool: &PgPool,
    workspace_project_id: Option<&str>,
    include_archived: bool,
) -> AppResult<Vec<AiSessionSummary>> {
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            s.id, s.workspace_project_id, s.title, s.context_type, s.context_id,
            s.fiscal_year, s.archived, s.pinned, s.created_at, s.updated_at,
            COALESCE(m.cnt, 0)::bigint AS message_count
        FROM ai_sessions s
        LEFT JOIN (
            SELECT session_id, COUNT(*)::bigint AS cnt
            FROM ai_messages
            GROUP BY session_id
        ) m ON m.session_id = s.id
        WHERE 1=1
        "#,
    );
    if !include_archived {
        qb.push(" AND s.archived = FALSE");
    }
    if let Some(pid) = workspace_project_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        qb.push(" AND s.workspace_project_id = ")
            .push_bind(pid.to_string());
    }
    qb.push(" ORDER BY s.pinned DESC, s.updated_at DESC LIMIT 100");

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to list AI sessions: {e}")))?;

    Ok(rows.iter().map(row_to_session).collect())
}

pub async fn create_session(
    pool: &PgPool,
    req: &AiSessionCreateRequest,
) -> AppResult<AiSessionSummary> {
    let id = format!("sess_{}", Uuid::new_v4().simple());
    let title = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("新規政策リサーチ")
        .to_string();
    let context_type = req
        .context_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("general");
    let ws_id = req
        .workspace_project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default");

    let row = sqlx::query(
        r#"
        INSERT INTO ai_sessions (id, workspace_project_id, title, context_type, context_id, fiscal_year)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, workspace_project_id, title, context_type, context_id, fiscal_year, archived, pinned, created_at, updated_at, 0::bigint AS message_count
        "#,
    )
    .bind(&id)
    .bind(ws_id)
    .bind(&title)
    .bind(context_type)
    .bind(&req.context_id)
    .bind(req.fiscal_year)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to create AI session: {e}")))?;

    Ok(row_to_session(&row))
}

pub async fn get_session_with_messages(
    pool: &PgPool,
    session_id: &str,
) -> AppResult<(AiSessionSummary, Vec<AiMessage>)> {
    let srow = sqlx::query(
        r#"
        SELECT
            s.id, s.workspace_project_id, s.title, s.context_type, s.context_id,
            s.fiscal_year, s.archived, s.pinned, s.created_at, s.updated_at,
            (SELECT COUNT(*)::bigint FROM ai_messages WHERE session_id = s.id) AS message_count
        FROM ai_sessions s
        WHERE s.id = $1
        "#,
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to fetch AI session: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("AI session not found: {session_id}")))?;

    let mrows = sqlx::query(
        r#"
        SELECT id, session_id, role, action, content, thinking_text, thinking_steps, citations,
               provider_used, model_used, fallback_notice, latency_ms, created_at
        FROM ai_messages
        WHERE session_id = $1
        ORDER BY created_at ASC, id ASC
        "#,
    )
    .bind(session_id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to fetch AI messages: {e}")))?;

    Ok((
        row_to_session(&srow),
        mrows.iter().map(row_to_message).collect(),
    ))
}

pub async fn update_session(
    pool: &PgPool,
    session_id: &str,
    req: &AiSessionUpdateRequest,
) -> AppResult<AiSessionSummary> {
    let existing = sqlx::query(
        "SELECT title, pinned, archived, workspace_project_id FROM ai_sessions WHERE id = $1",
    )
    .bind(session_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load AI session: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("AI session not found: {session_id}")))?;

    let title = req
        .title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get("title").unwrap_or_default());
    let pinned = req
        .pinned
        .unwrap_or_else(|| existing.try_get("pinned").unwrap_or(false));
    let archived = req
        .archived
        .unwrap_or_else(|| existing.try_get("archived").unwrap_or(false));
    let ws_id: Option<String> = req
        .workspace_project_id
        .clone()
        .or_else(|| existing.try_get("workspace_project_id").ok().flatten());

    let row = sqlx::query(
        r#"
        UPDATE ai_sessions
        SET title = $2, pinned = $3, archived = $4, workspace_project_id = $5, updated_at = now()
        WHERE id = $1
        RETURNING
            id, workspace_project_id, title, context_type, context_id, fiscal_year, archived, pinned, created_at, updated_at,
            (SELECT COUNT(*)::bigint FROM ai_messages WHERE session_id = $1) AS message_count
        "#,
    )
    .bind(session_id)
    .bind(&title)
    .bind(pinned)
    .bind(archived)
    .bind(&ws_id)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to update AI session: {e}")))?;

    Ok(row_to_session(&row))
}

pub async fn delete_session(pool: &PgPool, session_id: &str) -> AppResult<()> {
    let res = sqlx::query("DELETE FROM ai_sessions WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to delete AI session: {e}")))?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "AI session not found: {session_id}"
        )));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn append_message(
    pool: &PgPool,
    session_id: &str,
    role: &str,
    action: Option<&str>,
    content: &str,
    thinking_text: Option<&str>,
    thinking_steps: &[AiThinkingStep],
    citations: &[AiCitation],
    provider_used: Option<&str>,
    model_used: Option<&str>,
    fallback_notice: Option<&str>,
    latency_ms: i32,
) -> AppResult<AiMessage> {
    let id = format!("msg_{}", Uuid::new_v4().simple());
    let steps_json = serde_json::to_value(thinking_steps).unwrap_or(Value::Array(Vec::new()));
    let cits_json = serde_json::to_value(citations).unwrap_or(Value::Array(Vec::new()));

    let row = sqlx::query(
        r#"
        INSERT INTO ai_messages (
            id, session_id, role, action, content, thinking_text, thinking_steps,
            citations, provider_used, model_used, fallback_notice, latency_ms
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        RETURNING id, session_id, role, action, content, thinking_text, thinking_steps, citations,
                  provider_used, model_used, fallback_notice, latency_ms, created_at
        "#,
    )
    .bind(&id)
    .bind(session_id)
    .bind(role)
    .bind(action)
    .bind(content)
    .bind(thinking_text)
    .bind(&steps_json)
    .bind(&cits_json)
    .bind(provider_used)
    .bind(model_used)
    .bind(fallback_notice)
    .bind(latency_ms)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to persist AI message: {e}")))?;

    let _ = sqlx::query("UPDATE ai_sessions SET updated_at = now() WHERE id = $1")
        .bind(session_id)
        .execute(pool)
        .await;

    Ok(row_to_message(&row))
}
