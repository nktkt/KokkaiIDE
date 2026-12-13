//! PostgreSQL connection pool, health check, corpus statistics, and `index_meta` helpers.

use std::collections::BTreeMap;
use std::time::Duration;

use chrono::Utc;
use kokkaiide_models::{
    AppError, AppResult, HealthDatabaseStatus, HealthResponse, StatsCounts, StatsResponse,
};
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};

pub const DEFAULT_DATABASE_URL: &str = "postgres://kokkaiide:kokkaiide@127.0.0.1:5434/kokkaiide";

/// Create a `sqlx::PgPool` configured with `SET jit = off` so PGroonga queries stay <15ms.
pub async fn create_pool(database_url: &str) -> AppResult<PgPool> {
    let url = if database_url.trim().is_empty() {
        DEFAULT_DATABASE_URL
    } else {
        database_url.trim()
    };

    PgPoolOptions::new()
        .max_connections(20)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(10))
        .idle_timeout(Duration::from_secs(300))
        .after_connect(|conn, _meta| {
            Box::pin(async move {
                sqlx::query("SET jit = off").execute(conn).await?;
                Ok(())
            })
        })
        .connect(url)
        .await
        .map_err(|e| AppError::ServiceUnavailable(format!("Failed to connect to PostgreSQL: {e}")))
}

pub async fn get_health(pool: &PgPool) -> HealthResponse {
    let ts = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    match sqlx::query_scalar::<_, Option<String>>(
        "SELECT extversion::text FROM pg_extension WHERE extname = 'pgroonga' LIMIT 1",
    )
    .fetch_optional(pool)
    .await
    {
        Ok(Some(Some(ver))) => HealthResponse {
            status: "ok".to_string(),
            service: "kokkaiide-server".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            database: HealthDatabaseStatus {
                connected: true,
                pgroonga: true,
                pgroonga_version: Some(ver),
            },
            timestamp: ts,
        },
        Ok(_) => HealthResponse {
            status: "degraded".to_string(),
            service: "kokkaiide-server".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            database: HealthDatabaseStatus {
                connected: true,
                pgroonga: false,
                pgroonga_version: None,
            },
            timestamp: ts,
        },
        Err(_) => HealthResponse {
            status: "degraded".to_string(),
            service: "kokkaiide-server".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            database: HealthDatabaseStatus {
                connected: false,
                pgroonga: false,
                pgroonga_version: None,
            },
            timestamp: ts,
        },
    }
}

pub async fn get_meta_map(pool: &PgPool) -> AppResult<BTreeMap<String, String>> {
    let rows = sqlx::query("SELECT key, value FROM index_meta ORDER BY key ASC")
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to read index_meta: {e}")))?;

    let mut map = BTreeMap::new();
    for r in rows {
        let k: String = r.try_get("key").unwrap_or_default();
        let v: String = r.try_get("value").unwrap_or_default();
        map.insert(k, v);
    }
    Ok(map)
}

pub async fn set_meta(pool: &PgPool, key: &str, value: &str) -> AppResult<()> {
    sqlx::query(
        r#"
        INSERT INTO index_meta (key, value, updated_at)
        VALUES ($1, $2, now())
        ON CONFLICT (key) DO UPDATE
        SET value = EXCLUDED.value, updated_at = now()
        "#,
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to write index_meta[{key}]: {e}")))?;
    Ok(())
}

pub async fn get_available_fiscal_years(pool: &PgPool) -> AppResult<Vec<i32>> {
    sqlx::query_scalar::<_, i32>(
        "SELECT DISTINCT fiscal_year FROM rs_projects ORDER BY fiscal_year DESC",
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load fiscal years: {e}")))
}

pub async fn get_latest_fiscal_year(pool: &PgPool) -> AppResult<Option<i32>> {
    sqlx::query_scalar::<_, Option<i32>>("SELECT MAX(fiscal_year) FROM rs_projects")
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to load latest fiscal year: {e}")))
}

pub async fn get_stats(pool: &PgPool) -> AppResult<StatsResponse> {
    let counts_row = sqlx::query(
        r#"
        SELECT
            (SELECT COUNT(*) FROM rs_projects) AS rs_projects,
            (SELECT COUNT(DISTINCT project_id) FROM rs_projects) AS rs_projects_distinct,
            (SELECT COUNT(*) FROM rs_expenditures) AS rs_expenditures,
            (SELECT COUNT(*) FROM rs_expenditure_links) AS rs_expenditure_links,
            (SELECT COUNT(*) FROM rs_kpis) AS rs_kpis,
            (SELECT COUNT(*) FROM mof_budgets) AS mof_budgets,
            (SELECT COUNT(*) FROM diet_meetings) AS diet_meetings,
            (SELECT COUNT(*) FROM diet_speeches) AS diet_speeches,
            (SELECT COUNT(*) FROM diet_questions) AS diet_questions,
            (SELECT COUNT(*) FROM cross_references) AS cross_references,
            (SELECT COUNT(*) FROM diagnostics) AS diagnostics
        "#,
    )
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to query table counts: {e}")))?;

    let counts = StatsCounts {
        rs_projects: counts_row.try_get("rs_projects").unwrap_or(0),
        rs_projects_distinct: counts_row.try_get("rs_projects_distinct").unwrap_or(0),
        rs_expenditures: counts_row.try_get("rs_expenditures").unwrap_or(0),
        rs_expenditure_links: counts_row.try_get("rs_expenditure_links").unwrap_or(0),
        rs_kpis: counts_row.try_get("rs_kpis").unwrap_or(0),
        mof_budgets: counts_row.try_get("mof_budgets").unwrap_or(0),
        diet_meetings: counts_row.try_get("diet_meetings").unwrap_or(0),
        diet_speeches: counts_row.try_get("diet_speeches").unwrap_or(0),
        diet_questions: counts_row.try_get("diet_questions").unwrap_or(0),
        cross_references: counts_row.try_get("cross_references").unwrap_or(0),
        diagnostics: counts_row.try_get("diagnostics").unwrap_or(0),
    };

    let fiscal_years = get_available_fiscal_years(pool).await?;
    let latest_fiscal_year = fiscal_years.first().copied();

    let diet_sessions: Vec<i32> = sqlx::query_scalar(
        "SELECT DISTINCT session_number FROM diet_meetings ORDER BY session_number DESC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let houses: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT house FROM diet_meetings WHERE house <> '' ORDER BY house ASC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let ministries: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT ministry FROM rs_projects WHERE ministry <> '' ORDER BY ministry ASC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let sev_rows = sqlx::query(
        "SELECT severity, COUNT(*)::bigint AS cnt FROM diagnostics GROUP BY severity",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut diagnostics_by_severity = BTreeMap::new();
    diagnostics_by_severity.insert("error".to_string(), 0);
    diagnostics_by_severity.insert("warning".to_string(), 0);
    diagnostics_by_severity.insert("info".to_string(), 0);
    for r in sev_rows {
        let k: String = r.try_get("severity").unwrap_or_default();
        let c: i64 = r.try_get("cnt").unwrap_or(0);
        diagnostics_by_severity.insert(k, c);
    }

    let rule_rows = sqlx::query(
        "SELECT rule_code, COUNT(*)::bigint AS cnt FROM diagnostics GROUP BY rule_code",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let mut diagnostics_by_rule = BTreeMap::new();
    for code in [
        "DEEP_SUBCONTRACT",
        "SINGLE_BID_HIGH",
        "LOW_EXECUTION",
        "KPI_DRIFT",
        "POLICY_OVERLAP",
    ] {
        diagnostics_by_rule.insert(code.to_string(), 0);
    }
    for r in rule_rows {
        let k: String = r.try_get("rule_code").unwrap_or_default();
        let c: i64 = r.try_get("cnt").unwrap_or(0);
        diagnostics_by_rule.insert(k, c);
    }

    let meta = get_meta_map(pool).await?;

    Ok(StatsResponse {
        counts,
        fiscal_years,
        latest_fiscal_year,
        diet_sessions,
        houses,
        ministries,
        diagnostics_by_severity,
        diagnostics_by_rule,
        meta,
    })
}
