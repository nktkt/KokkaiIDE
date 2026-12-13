//! Workspace Research Projects, Annotations, Activity History, and User Preferences.

use chrono::{DateTime, Utc};
use kokkaiide_models::{
    ActivityHistoryCreateRequest, ActivityHistoryItem, AppError, AppResult, WorkspaceAnnotation,
    WorkspaceAnnotationCreateRequest, WorkspaceAnnotationUpdateRequest, WorkspaceProject,
    WorkspaceProjectCreateRequest, WorkspaceProjectUpdateRequest,
};
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};
use uuid::Uuid;

fn fmt_ts(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn row_to_project(r: &sqlx::postgres::PgRow) -> WorkspaceProject {
    let created: DateTime<Utc> = r.try_get("created_at").unwrap_or_else(|_| Utc::now());
    let updated: DateTime<Utc> = r.try_get("updated_at").unwrap_or_else(|_| Utc::now());
    WorkspaceProject {
        id: r.try_get("id").unwrap_or_default(),
        name: r.try_get("name").unwrap_or_default(),
        description: r.try_get("description").unwrap_or_default(),
        color: r.try_get("color").unwrap_or_else(|_| "sky".to_string()),
        archived: r.try_get("archived").unwrap_or(false),
        pinned: r.try_get("pinned").unwrap_or(false),
        annotation_count: r.try_get("annotation_count").unwrap_or(0),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

pub async fn list_workspace_projects(
    pool: &PgPool,
    include_archived: bool,
) -> AppResult<Vec<WorkspaceProject>> {
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            p.id, p.name, p.description, p.color, p.archived, p.pinned, p.created_at, p.updated_at,
            COALESCE(a.cnt, 0)::bigint AS annotation_count
        FROM workspace_projects p
        LEFT JOIN (
            SELECT workspace_project_id, COUNT(*)::bigint AS cnt
            FROM workspace_annotations
            GROUP BY workspace_project_id
        ) a ON a.workspace_project_id = p.id
        "#,
    );
    if !include_archived {
        qb.push(" WHERE p.archived = FALSE");
    }
    qb.push(" ORDER BY p.pinned DESC, (p.id = 'default') DESC, p.updated_at DESC");

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to list workspace projects: {e}")))?;

    Ok(rows.iter().map(row_to_project).collect())
}

pub async fn create_workspace_project(
    pool: &PgPool,
    req: &WorkspaceProjectCreateRequest,
) -> AppResult<WorkspaceProject> {
    let name = req.name.trim();
    if name.is_empty() {
        return Err(AppError::BadRequest("Project name must not be empty".into()));
    }
    let id = format!("proj_{}", Uuid::new_v4().simple());
    let color = if req.color.trim().is_empty() {
        "sky"
    } else {
        req.color.trim()
    };

    let row = sqlx::query(
        r#"
        INSERT INTO workspace_projects (id, name, description, color)
        VALUES ($1, $2, $3, $4)
        RETURNING id, name, description, color, archived, pinned, created_at, updated_at, 0::bigint AS annotation_count
        "#,
    )
    .bind(&id)
    .bind(name)
    .bind(req.description.trim())
    .bind(color)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to create workspace project: {e}")))?;

    Ok(row_to_project(&row))
}

pub async fn update_workspace_project(
    pool: &PgPool,
    id: &str,
    req: &WorkspaceProjectUpdateRequest,
) -> AppResult<WorkspaceProject> {
    if id == "default" && req.archived == Some(true) {
        return Err(AppError::BadRequest(
            "Default workspace project cannot be archived".into(),
        ));
    }

    let existing = sqlx::query(
        "SELECT name, description, color, pinned, archived FROM workspace_projects WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to fetch workspace project: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Workspace project not found: {id}")))?;

    let name = req
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get("name").unwrap_or_default());
    let description = req
        .description
        .as_deref()
        .map(str::trim)
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get("description").unwrap_or_default());
    let color = req
        .color
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get("color").unwrap_or_else(|_| "sky".to_string()));
    let pinned = req
        .pinned
        .unwrap_or_else(|| existing.try_get("pinned").unwrap_or(false));
    let archived = req
        .archived
        .unwrap_or_else(|| existing.try_get("archived").unwrap_or(false));

    let row = sqlx::query(
        r#"
        UPDATE workspace_projects
        SET name = $2,
            description = $3,
            color = $4,
            pinned = $5,
            archived = $6,
            archived_at = CASE WHEN $6 THEN COALESCE(archived_at, now()) ELSE NULL END,
            updated_at = now()
        WHERE id = $1
        RETURNING
            id, name, description, color, archived, pinned, created_at, updated_at,
            (SELECT COUNT(*)::bigint FROM workspace_annotations WHERE workspace_project_id = $1) AS annotation_count
        "#,
    )
    .bind(id)
    .bind(&name)
    .bind(&description)
    .bind(&color)
    .bind(pinned)
    .bind(archived)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to update workspace project: {e}")))?;

    Ok(row_to_project(&row))
}

pub async fn delete_workspace_project(pool: &PgPool, id: &str) -> AppResult<()> {
    if id == "default" {
        return Err(AppError::BadRequest(
            "Default workspace project cannot be deleted".into(),
        ));
    }
    let res = sqlx::query("DELETE FROM workspace_projects WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to delete workspace project: {e}")))?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "Workspace project not found: {id}"
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Annotations
// ---------------------------------------------------------------------------

fn row_to_annotation(r: &sqlx::postgres::PgRow) -> WorkspaceAnnotation {
    let created: DateTime<Utc> = r.try_get("created_at").unwrap_or_else(|_| Utc::now());
    let updated: DateTime<Utc> = r.try_get("updated_at").unwrap_or_else(|_| Utc::now());
    WorkspaceAnnotation {
        id: r.try_get("id").unwrap_or_default(),
        workspace_project_id: r.try_get("workspace_project_id").unwrap_or_default(),
        target_type: r.try_get("target_type").unwrap_or_default(),
        target_id: r.try_get("target_id").unwrap_or_default(),
        fiscal_year: r.try_get("fiscal_year").ok().flatten(),
        target_title: r.try_get("target_title").unwrap_or_default(),
        anchor_line: r.try_get("anchor_line").unwrap_or(1),
        quote_text: r.try_get("quote_text").unwrap_or_default(),
        memo: r.try_get("memo").unwrap_or_default(),
        color: r.try_get("color").unwrap_or_else(|_| "amber".to_string()),
        tags: r.try_get("tags").unwrap_or_default(),
        created_at: fmt_ts(created),
        updated_at: fmt_ts(updated),
    }
}

#[derive(Debug, Clone, Default)]
pub struct AnnotationFilter {
    pub workspace_project_id: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub fiscal_year: Option<i32>,
}

pub async fn list_annotations(
    pool: &PgPool,
    f: &AnnotationFilter,
) -> AppResult<Vec<WorkspaceAnnotation>> {
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            id, workspace_project_id, target_type, target_id, fiscal_year, target_title,
            anchor_line, quote_text, memo, color, tags, created_at, updated_at
        FROM workspace_annotations
        WHERE 1=1
        "#,
    );
    if let Some(pid) = f
        .workspace_project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        qb.push(" AND workspace_project_id = ")
            .push_bind(pid.to_string());
    }
    if let Some(tt) = f.target_type.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND target_type = ").push_bind(tt.to_string());
    }
    if let Some(tid) = f.target_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND target_id = ").push_bind(tid.to_string());
    }
    if let Some(fy) = f.fiscal_year {
        qb.push(" AND fiscal_year = ").push_bind(fy);
    }
    qb.push(" ORDER BY updated_at DESC, created_at DESC LIMIT 500");

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to list annotations: {e}")))?;

    Ok(rows.iter().map(row_to_annotation).collect())
}

pub async fn create_annotation(
    pool: &PgPool,
    req: &WorkspaceAnnotationCreateRequest,
) -> AppResult<WorkspaceAnnotation> {
    if req.target_type.trim().is_empty() || req.target_id.trim().is_empty() {
        return Err(AppError::BadRequest(
            "target_type and target_id are required".into(),
        ));
    }
    let id = format!("ann_{}", Uuid::new_v4().simple());
    let proj_id = if req.workspace_project_id.trim().is_empty() {
        "default"
    } else {
        req.workspace_project_id.trim()
    };
    let color = if req.color.trim().is_empty() {
        "amber"
    } else {
        req.color.trim()
    };

    let row = sqlx::query(
        r#"
        INSERT INTO workspace_annotations (
            id, workspace_project_id, target_type, target_id, fiscal_year,
            target_title, anchor_line, quote_text, memo, color, tags
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        RETURNING
            id, workspace_project_id, target_type, target_id, fiscal_year, target_title,
            anchor_line, quote_text, memo, color, tags, created_at, updated_at
        "#,
    )
    .bind(&id)
    .bind(proj_id)
    .bind(req.target_type.trim())
    .bind(req.target_id.trim())
    .bind(req.fiscal_year)
    .bind(req.target_title.trim())
    .bind(req.anchor_line.max(1))
    .bind(&req.quote_text)
    .bind(&req.memo)
    .bind(color)
    .bind(&req.tags)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::BadRequest(format!("Failed to create annotation: {e}")))?;

    Ok(row_to_annotation(&row))
}

pub async fn update_annotation(
    pool: &PgPool,
    id: &str,
    req: &WorkspaceAnnotationUpdateRequest,
) -> AppResult<WorkspaceAnnotation> {
    let existing = sqlx::query(
        "SELECT memo, color, tags, workspace_project_id FROM workspace_annotations WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load annotation: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Annotation not found: {id}")))?;

    let memo = req
        .memo
        .clone()
        .unwrap_or_else(|| existing.try_get("memo").unwrap_or_default());
    let color = req
        .color
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get("color").unwrap_or_else(|_| "amber".to_string()));
    let tags = req
        .tags
        .clone()
        .unwrap_or_else(|| existing.try_get("tags").unwrap_or_default());
    let proj_id = req
        .workspace_project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| existing.try_get("workspace_project_id").unwrap_or_default());

    let row = sqlx::query(
        r#"
        UPDATE workspace_annotations
        SET memo = $2, color = $3, tags = $4, workspace_project_id = $5, updated_at = now()
        WHERE id = $1
        RETURNING
            id, workspace_project_id, target_type, target_id, fiscal_year, target_title,
            anchor_line, quote_text, memo, color, tags, created_at, updated_at
        "#,
    )
    .bind(id)
    .bind(&memo)
    .bind(&color)
    .bind(&tags)
    .bind(&proj_id)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to update annotation: {e}")))?;

    Ok(row_to_annotation(&row))
}

pub async fn delete_annotation(pool: &PgPool, id: &str) -> AppResult<()> {
    let res = sqlx::query("DELETE FROM workspace_annotations WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to delete annotation: {e}")))?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("Annotation not found: {id}")));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Activity History
// ---------------------------------------------------------------------------

fn row_to_history(r: &sqlx::postgres::PgRow) -> ActivityHistoryItem {
    let created: DateTime<Utc> = r.try_get("created_at").unwrap_or_else(|_| Utc::now());
    ActivityHistoryItem {
        id: r.try_get("id").unwrap_or(0),
        kind: r.try_get("kind").unwrap_or_default(),
        title: r.try_get("title").unwrap_or_default(),
        query_text: r.try_get("query_text").ok().flatten(),
        target_type: r.try_get("target_type").ok().flatten(),
        target_id: r.try_get("target_id").ok().flatten(),
        fiscal_year: r.try_get("fiscal_year").ok().flatten(),
        metadata: r
            .try_get::<Value, _>("metadata")
            .unwrap_or_else(|_| json!({})),
        created_at: fmt_ts(created),
    }
}

pub async fn list_history(
    pool: &PgPool,
    kind: Option<&str>,
    limit: i64,
) -> AppResult<Vec<ActivityHistoryItem>> {
    let eff_limit = limit.clamp(1, 200);
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        "SELECT id, kind, title, query_text, target_type, target_id, fiscal_year, metadata, created_at FROM activity_history WHERE 1=1",
    );
    if let Some(k) = kind.map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND kind = ").push_bind(k.to_string());
    }
    qb.push(" ORDER BY created_at DESC, id DESC LIMIT ")
        .push_bind(eff_limit);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to list activity history: {e}")))?;

    Ok(rows.iter().map(row_to_history).collect())
}

pub async fn record_history(
    pool: &PgPool,
    req: &ActivityHistoryCreateRequest,
) -> AppResult<ActivityHistoryItem> {
    if req.kind.trim().is_empty() {
        return Err(AppError::BadRequest("kind is required".into()));
    }
    let row = sqlx::query(
        r#"
        INSERT INTO activity_history (kind, title, query_text, target_type, target_id, fiscal_year, metadata)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id, kind, title, query_text, target_type, target_id, fiscal_year, metadata, created_at
        "#,
    )
    .bind(req.kind.trim())
    .bind(req.title.trim())
    .bind(&req.query_text)
    .bind(&req.target_type)
    .bind(&req.target_id)
    .bind(req.fiscal_year)
    .bind(&req.metadata)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to record activity history: {e}")))?;

    Ok(row_to_history(&row))
}

pub async fn clear_history(pool: &PgPool) -> AppResult<()> {
    sqlx::query("DELETE FROM activity_history")
        .execute(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to clear history: {e}")))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// User Preferences
// ---------------------------------------------------------------------------

pub fn default_prefs_json() -> Value {
    json!({
        "theme": "dark",
        "layout_preset": "standard",
        "font_family": "sans",
        "font_size": 14,
        "line_height": 1.75,
        "default_fiscal_year": null,
        "show_entity_highlights": true,
        "active_workspace_project_id": "default"
    })
}

pub async fn get_preferences(pool: &PgPool) -> AppResult<Value> {
    let row = sqlx::query_scalar::<_, Value>(
        "SELECT prefs FROM user_preferences WHERE id = 'default'",
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load preferences: {e}")))?;

    let mut base = default_prefs_json();
    if let (Some(base_obj), Some(Value::Object(stored_obj))) = (base.as_object_mut(), row) {
        for (k, v) in stored_obj {
            base_obj.insert(k, v);
        }
    }
    Ok(base)
}

pub async fn update_preferences(pool: &PgPool, incoming: &Value) -> AppResult<Value> {
    let mut current = get_preferences(pool).await?;
    if let (Some(cur_obj), Some(inc_obj)) = (current.as_object_mut(), incoming.as_object()) {
        for (k, v) in inc_obj {
            cur_obj.insert(k.clone(), v.clone());
        }
    }

    sqlx::query(
        r#"
        INSERT INTO user_preferences (id, prefs, updated_at)
        VALUES ('default', $1, now())
        ON CONFLICT (id) DO UPDATE SET prefs = EXCLUDED.prefs, updated_at = now()
        "#,
    )
    .bind(&current)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to save preferences: {e}")))?;

    Ok(current)
}
