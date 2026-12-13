//! Fiscal & Governance Linter diagnostics query layer (Problem Panel `⌘J`).

use std::collections::BTreeMap;

use kokkaiide_models::{AppError, AppResult, DiagnosticItem, DiagnosticsListResponse};
use serde_json::Value;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::text_utils::prepare_pgroonga_query;

#[derive(Debug, Clone, Default)]
pub struct DiagnosticsQuery {
    pub rule_code: Option<String>,
    pub severity: Option<String>,
    pub ministry: Option<String>,
    pub fiscal_year: Option<i32>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub q: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list_diagnostics(
    pool: &PgPool,
    q: &DiagnosticsQuery,
) -> AppResult<DiagnosticsListResponse> {
    let limit = q.limit.clamp(1, 200);
    let offset = q.offset.max(0);
    let pgr_q = q
        .q
        .as_deref()
        .map(prepare_pgroonga_query)
        .filter(|s| !s.is_empty());

    match list_diagnostics_inner(pool, q, pgr_q.as_deref(), limit, offset, true).await {
        Ok(res) => Ok(res),
        Err(_) if pgr_q.is_some() => {
            list_diagnostics_inner(pool, q, pgr_q.as_deref(), limit, offset, false).await
        }
        Err(e) => Err(e),
    }
}

async fn list_diagnostics_inner(
    pool: &PgPool,
    q: &DiagnosticsQuery,
    pgr_q: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<DiagnosticsListResponse> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let apply_where = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE 1=1");
        if let Some(rc) = q.rule_code.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND rule_code = ").push_bind(rc.to_string());
        }
        if let Some(sev) = q.severity.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND severity = ").push_bind(sev.to_string());
        }
        if let Some(m) = q.ministry.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND ministry = ").push_bind(m.to_string());
        }
        if let Some(fy) = q.fiscal_year {
            qb.push(" AND fiscal_year = ").push_bind(fy);
        }
        if let Some(tt) = q.target_type.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND target_type = ").push_bind(tt.to_string());
        }
        if let Some(tid) = q.target_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND target_id = ").push_bind(tid.to_string());
        }
        if let Some(kw) = pgr_q {
            qb.push(" AND (title ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR detail ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR ministry ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR project_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(")");
        }
    };

    let mut cqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT COUNT(*)::bigint FROM diagnostics");
    apply_where(&mut cqb);
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Diagnostics count failed: {e}")))?;

    let mut sqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT severity, COUNT(*)::bigint AS cnt FROM diagnostics");
    apply_where(&mut sqb);
    sqb.push(" GROUP BY severity");
    let sev_rows = sqb.build().fetch_all(pool).await.unwrap_or_default();

    let mut counts_by_severity = BTreeMap::new();
    counts_by_severity.insert("error".to_string(), 0);
    counts_by_severity.insert("warning".to_string(), 0);
    counts_by_severity.insert("info".to_string(), 0);
    for r in sev_rows {
        counts_by_severity.insert(
            r.try_get("severity").unwrap_or_default(),
            r.try_get("cnt").unwrap_or(0),
        );
    }

    let mut rqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT rule_code, COUNT(*)::bigint AS cnt FROM diagnostics");
    apply_where(&mut rqb);
    rqb.push(" GROUP BY rule_code");
    let rule_rows = rqb.build().fetch_all(pool).await.unwrap_or_default();

    let mut counts_by_rule = BTreeMap::new();
    for code in [
        "DEEP_SUBCONTRACT",
        "SINGLE_BID_HIGH",
        "LOW_EXECUTION",
        "KPI_DRIFT",
        "POLICY_OVERLAP",
    ] {
        counts_by_rule.insert(code.to_string(), 0);
    }
    for r in rule_rows {
        counts_by_rule.insert(
            r.try_get("rule_code").unwrap_or_default(),
            r.try_get("cnt").unwrap_or(0),
        );
    }

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT id, rule_code, rule_label, severity, target_type, target_id,
               fiscal_year, ministry, project_name, title, detail, metrics_json
        FROM diagnostics
        "#,
    );
    apply_where(&mut qb);
    qb.push(
        " ORDER BY CASE severity WHEN 'error' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END, fiscal_year DESC, rule_code ASC, id ASC LIMIT ",
    )
    .push_bind(limit)
    .push(" OFFSET ")
    .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Diagnostics list failed: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| DiagnosticItem {
            id: r.try_get("id").unwrap_or_default(),
            rule_code: r.try_get("rule_code").unwrap_or_default(),
            rule_label: r.try_get("rule_label").unwrap_or_default(),
            severity: r.try_get("severity").unwrap_or_default(),
            target_type: r.try_get("target_type").unwrap_or_default(),
            target_id: r.try_get("target_id").unwrap_or_default(),
            fiscal_year: r.try_get("fiscal_year").unwrap_or(0),
            ministry: r.try_get("ministry").unwrap_or_default(),
            project_name: r.try_get("project_name").unwrap_or_default(),
            title: r.try_get("title").unwrap_or_default(),
            detail: r.try_get("detail").unwrap_or_default(),
            metrics: r
                .try_get::<Value, _>("metrics_json")
                .unwrap_or_else(|_| Value::Object(Default::default())),
        })
        .collect();

    Ok(DiagnosticsListResponse {
        total,
        counts_by_severity,
        counts_by_rule,
        items,
    })
}
