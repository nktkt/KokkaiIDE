//! Analytics Overview dashboard aggregations with in-memory caching.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use kokkaiide_models::{
    AnalyticsOverviewResponse, AnalyticsSummary, AppError, AppResult, DeepestSubcontractProject,
    DiagnosticBreakdownItem, MinistryBudgetSummary, SpeechCommitteeSummary, SpeechMonthTrend,
    SubcontractDepthBucket, TopRecipientSummary,
};
use kokkaiide_parser::{build_money_graph, rule_label_for, ExpenditureLinkInput, ExpenditureNodeInput};
use parking_lot::RwLock;
use sqlx::{PgPool, Row};

use crate::pool::get_available_fiscal_years;

fn analytics_cache() -> &'static RwLock<HashMap<i32, AnalyticsOverviewResponse>> {
    static CACHE: OnceLock<RwLock<HashMap<i32, AnalyticsOverviewResponse>>> = OnceLock::new();
    CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

pub fn invalidate_analytics_cache() {
    analytics_cache().write().clear();
}

pub async fn get_analytics_overview(
    pool: &PgPool,
    fiscal_year: Option<i32>,
) -> AppResult<AnalyticsOverviewResponse> {
    let available_years = get_available_fiscal_years(pool).await?;
    let fy = fiscal_year
        .or_else(|| available_years.first().copied())
        .unwrap_or(0);

    if fy > 0 {
        if let Some(cached) = analytics_cache().read().get(&fy) {
            return Ok(cached.clone());
        }
    }

    // Run independent DB queries concurrently
    let sum_fut = sqlx::query(
        r#"
        SELECT
            COUNT(*)::bigint AS total_projects,
            COALESCE(SUM(total_budget), 0)::bigint AS total_budget,
            COALESCE(SUM(execution_amount), 0)::bigint AS total_execution
        FROM rs_projects
        WHERE fiscal_year = $1
        "#,
    )
    .bind(fy)
    .fetch_one(pool);

    let counts_fut = sqlx::query(
        r#"
        SELECT
            (SELECT COUNT(*)::bigint FROM rs_expenditures WHERE fiscal_year = $1) AS exp_cnt,
            (SELECT COUNT(*)::bigint FROM diet_speeches) AS speech_cnt,
            (SELECT COUNT(*)::bigint FROM diagnostics WHERE fiscal_year = $1) AS diag_cnt
        "#,
    )
    .bind(fy)
    .fetch_one(pool);

    let ministry_fut = sqlx::query(
        r#"
        SELECT
            ministry,
            COUNT(*)::bigint AS project_count,
            COALESCE(SUM(total_budget), 0)::bigint AS total_budget,
            COALESCE(SUM(execution_amount), 0)::bigint AS total_execution,
            COALESCE(SUM(carryover), 0)::bigint AS carryover
        FROM rs_projects
        WHERE fiscal_year = $1 AND ministry <> ''
        GROUP BY ministry
        ORDER BY total_budget DESC
        "#,
    )
    .bind(fy)
    .fetch_all(pool);

    let recip_fut = sqlx::query(
        r#"
        SELECT
            e.corporate_number,
            MAX(e.recipient_name) AS recipient_name,
            COALESCE(SUM(e.amount), 0)::bigint AS total_amount,
            COUNT(DISTINCT e.project_id)::bigint AS project_count,
            COUNT(DISTINCT p.ministry)::bigint AS ministry_count,
            COALESCE(SUM(CASE WHEN e.is_single_bid THEN e.amount ELSE 0 END), 0)::bigint AS single_bid_amount
        FROM rs_expenditures e
        JOIN rs_projects p ON p.fiscal_year = e.fiscal_year AND p.project_id = e.project_id
        WHERE e.fiscal_year = $1 AND e.corporate_number <> ''
        GROUP BY e.corporate_number
        ORDER BY total_amount DESC
        LIMIT 20
        "#,
    )
    .bind(fy)
    .fetch_all(pool);

    let links_fut = sqlx::query(
        r#"
        SELECT project_id, from_block_id, from_block_name, to_block_id, to_block_name, amount, flow_type
        FROM rs_expenditure_links
        WHERE fiscal_year = $1
        "#,
    )
    .bind(fy)
    .fetch_all(pool);

    let proj_meta_fut = sqlx::query(
        "SELECT project_id, project_name, ministry, total_budget FROM rs_projects WHERE fiscal_year = $1",
    )
    .bind(fy)
    .fetch_all(pool);

    let speech_month_fut = sqlx::query(
        r#"
        SELECT
            LEFT(meeting_date, 7) AS month,
            COUNT(*)::bigint AS speech_count,
            COUNT(DISTINCT issue_id)::bigint AS meeting_count
        FROM diet_speeches
        WHERE char_length(meeting_date) >= 7
        GROUP BY LEFT(meeting_date, 7)
        ORDER BY month ASC
        "#,
    )
    .fetch_all(pool);

    let speech_comm_fut = sqlx::query(
        r#"
        SELECT
            meeting_name,
            house,
            COUNT(*)::bigint AS speech_count,
            COUNT(DISTINCT issue_id)::bigint AS meeting_count
        FROM diet_speeches
        WHERE meeting_name <> ''
        GROUP BY meeting_name, house
        ORDER BY speech_count DESC
        LIMIT 15
        "#,
    )
    .fetch_all(pool);

    let diag_fut = sqlx::query(
        r#"
        SELECT
            rule_code,
            COUNT(*) FILTER (WHERE severity = 'error')::bigint AS error_count,
            COUNT(*) FILTER (WHERE severity = 'warning')::bigint AS warning_count,
            COUNT(*) FILTER (WHERE severity = 'info')::bigint AS info_count,
            COUNT(*)::bigint AS total
        FROM diagnostics
        WHERE fiscal_year = $1
        GROUP BY rule_code
        ORDER BY total DESC
        "#,
    )
    .bind(fy)
    .fetch_all(pool);

    let (
        sum_row,
        cnt_row,
        min_rows,
        recip_rows,
        link_rows,
        proj_meta_rows,
        month_rows,
        comm_rows,
        diag_rows,
    ) = tokio::try_join!(
        sum_fut,
        counts_fut,
        ministry_fut,
        recip_fut,
        links_fut,
        proj_meta_fut,
        speech_month_fut,
        speech_comm_fut,
        diag_fut
    )
    .map_err(|e| AppError::Internal(format!("Analytics overview query failed: {e}")))?;

    let total_projects: i64 = sum_row.try_get("total_projects").unwrap_or(0);
    let total_budget: i64 = sum_row.try_get("total_budget").unwrap_or(0);
    let total_execution: i64 = sum_row.try_get("total_execution").unwrap_or(0);
    let overall_execution_rate = if total_budget > 0 && total_execution > 0 {
        Some(((total_execution as f64 / total_budget as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let summary = AnalyticsSummary {
        total_projects,
        total_budget,
        total_execution,
        overall_execution_rate,
        total_expenditure_records: cnt_row.try_get("exp_cnt").unwrap_or(0),
        total_speeches: cnt_row.try_get("speech_cnt").unwrap_or(0),
        total_diagnostics: cnt_row.try_get("diag_cnt").unwrap_or(0),
    };

    let ministry_budgets: Vec<MinistryBudgetSummary> = min_rows
        .into_iter()
        .map(|r| {
            let tb: i64 = r.try_get("total_budget").unwrap_or(0);
            let ex: i64 = r.try_get("total_execution").unwrap_or(0);
            let rate = if tb > 0 && ex > 0 {
                Some(((ex as f64 / tb as f64) * 1000.0).round() / 10.0)
            } else {
                None
            };
            MinistryBudgetSummary {
                ministry: r.try_get("ministry").unwrap_or_default(),
                project_count: r.try_get("project_count").unwrap_or(0),
                total_budget: tb,
                total_execution: ex,
                execution_rate: rate,
                carryover: r.try_get("carryover").unwrap_or(0),
            }
        })
        .collect();

    let top_recipients: Vec<TopRecipientSummary> = recip_rows
        .into_iter()
        .map(|r| {
            let total_amount: i64 = r.try_get("total_amount").unwrap_or(0);
            let sb: i64 = r.try_get("single_bid_amount").unwrap_or(0);
            let sb_ratio = if total_amount > 0 {
                Some(((sb as f64 / total_amount as f64) * 1000.0).round() / 1000.0)
            } else {
                None
            };
            TopRecipientSummary {
                corporate_number: r.try_get("corporate_number").unwrap_or_default(),
                recipient_name: r.try_get("recipient_name").unwrap_or_default(),
                total_amount,
                project_count: r.try_get("project_count").unwrap_or(0),
                ministry_count: r.try_get("ministry_count").unwrap_or(0),
                single_bid_ratio: sb_ratio,
            }
        })
        .collect();

    // Compute subcontract depth distribution & deepest projects across fiscal_year
    let mut proj_meta: HashMap<String, (String, String, i64)> = HashMap::new();
    for r in proj_meta_rows {
        let pid: String = r.try_get("project_id").unwrap_or_default();
        proj_meta.insert(
            pid,
            (
                r.try_get("project_name").unwrap_or_default(),
                r.try_get("ministry").unwrap_or_default(),
                r.try_get("total_budget").unwrap_or(0),
            ),
        );
    }

    let mut links_by_pid: HashMap<String, Vec<ExpenditureLinkInput>> = HashMap::new();
    for r in link_rows {
        let pid: String = r.try_get("project_id").unwrap_or_default();
        links_by_pid.entry(pid).or_default().push(ExpenditureLinkInput {
            from_block_id: r.try_get("from_block_id").unwrap_or_default(),
            from_block_name: r.try_get("from_block_name").unwrap_or_default(),
            to_block_id: r.try_get("to_block_id").unwrap_or_default(),
            to_block_name: r.try_get("to_block_name").unwrap_or_default(),
            amount: r.try_get("amount").unwrap_or(0),
            flow_type: r.try_get("flow_type").unwrap_or_default(),
        });
    }

    let mut depth_buckets: BTreeMap<i32, (i64, i64)> = BTreeMap::new();
    let mut deepest: Vec<DeepestSubcontractProject> = Vec::new();
    for (pid, lnks) in &links_by_pid {
        let g = build_money_graph("", pid, &[] as &[ExpenditureNodeInput], lnks);
        let d = g.max_depth.max(1);
        let (pname, min, budget) = proj_meta
            .get(pid)
            .cloned()
            .unwrap_or_else(|| (pid.clone(), String::new(), 0));
        let entry = depth_buckets.entry(d).or_insert((0, 0));
        entry.0 += 1;
        entry.1 += budget.max(0);

        if d >= 2 {
            deepest.push(DeepestSubcontractProject {
                fiscal_year: fy,
                project_id: pid.clone(),
                project_name: pname,
                ministry: min,
                max_depth: d,
                total_budget: budget,
                block_count: g.block_count as i64,
            });
        }
    }

    deepest.sort_by(|a, b| {
        b.max_depth
            .cmp(&a.max_depth)
            .then_with(|| b.total_budget.cmp(&a.total_budget))
    });
    deepest.truncate(20);

    let subcontract_depth_distribution: Vec<SubcontractDepthBucket> = depth_buckets
        .into_iter()
        .map(|(depth, (project_count, total_amount))| SubcontractDepthBucket {
            depth,
            project_count,
            total_amount,
        })
        .collect();

    let speech_trends_by_month: Vec<SpeechMonthTrend> = month_rows
        .into_iter()
        .map(|r| SpeechMonthTrend {
            month: r.try_get("month").unwrap_or_default(),
            speech_count: r.try_get("speech_count").unwrap_or(0),
            meeting_count: r.try_get("meeting_count").unwrap_or(0),
        })
        .collect();

    let speech_by_committee: Vec<SpeechCommitteeSummary> = comm_rows
        .into_iter()
        .map(|r| SpeechCommitteeSummary {
            meeting_name: r.try_get("meeting_name").unwrap_or_default(),
            house: r.try_get("house").unwrap_or_default(),
            speech_count: r.try_get("speech_count").unwrap_or(0),
            meeting_count: r.try_get("meeting_count").unwrap_or(0),
        })
        .collect();

    let diagnostic_breakdown: Vec<DiagnosticBreakdownItem> = diag_rows
        .into_iter()
        .map(|r| {
            let rc: String = r.try_get("rule_code").unwrap_or_default();
            DiagnosticBreakdownItem {
                rule_label: rule_label_for(&rc).to_string(),
                rule_code: rc,
                error_count: r.try_get("error_count").unwrap_or(0),
                warning_count: r.try_get("warning_count").unwrap_or(0),
                info_count: r.try_get("info_count").unwrap_or(0),
                total: r.try_get("total").unwrap_or(0),
            }
        })
        .collect();

    let resp = AnalyticsOverviewResponse {
        fiscal_year: fy,
        available_years,
        summary,
        ministry_budgets,
        top_recipients,
        subcontract_depth_distribution,
        deepest_subcontract_projects: deepest,
        speech_trends_by_month,
        speech_by_committee,
        diagnostic_breakdown,
    };

    if fy > 0 {
        analytics_cache().write().insert(fy, resp.clone());
    }

    Ok(resp)
}
