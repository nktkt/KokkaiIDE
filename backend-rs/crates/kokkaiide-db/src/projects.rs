//! RS Projects list, hierarchy tree, detail view, Money Call Graph, and Year-over-Year Diff.

use std::collections::{BTreeMap, HashMap, HashSet};

use kokkaiide_models::{
    AppError, AppResult, BudgetDiffBlock, DiagnosticItem, ExpenditureItem, ExpenditureSummary,
    KpiDiffEntry, KpiDiffModified, KpiDiffs, KpiItem, MoneyGraphApiEdge, MoneyGraphApiNode,
    MoneyGraphApiRecipient, MoneyGraphResponse, NumericDelta, ProjectDetail, ProjectDetailResponse,
    ProjectDiffResponse, ProjectDiffSnapshot, ProjectListItem, ProjectListResponse,
    ProjectTextDiffs, ProjectTreeBureau, ProjectTreeLeaf, ProjectTreeMinistry, ProjectTreeResponse,
    ProjectYearSummary, RecipientDiffChanged, RecipientDiffEntry, RecipientDiffs, RelatedSpeechRef,
};
use kokkaiide_parser::{
    build_money_graph, compute_numeric_delta, compute_text_field_diff, ExpenditureLinkInput,
    ExpenditureNodeInput,
};
use serde_json::Value;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::pool::get_available_fiscal_years;
use crate::text_utils::prepare_pgroonga_query;

#[derive(Debug, Clone, Default)]
pub struct ProjectListQuery {
    pub fiscal_year: Option<i32>,
    pub all_years: bool,
    pub ministry: Option<String>,
    pub bureau: Option<String>,
    pub is_fund: Option<bool>,
    pub q: Option<String>,
    pub sort: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

fn parse_string_vec_json(val: Value) -> Vec<String> {
    match val {
        Value::Array(arr) => arr
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect(),
        _ => Vec::new(),
    }
}

pub async fn list_projects(pool: &PgPool, q: &ProjectListQuery) -> AppResult<ProjectListResponse> {
    let available_years = get_available_fiscal_years(pool).await?;
    let effective_fy = if q.all_years {
        q.fiscal_year
    } else {
        q.fiscal_year.or_else(|| available_years.first().copied())
    };
    let limit = q.limit.clamp(1, 200);
    let offset = q.offset.max(0);

    let pgr_q = q
        .q
        .as_deref()
        .map(prepare_pgroonga_query)
        .filter(|s| !s.is_empty());

    match list_projects_inner(pool, q, effective_fy, &available_years, pgr_q.as_deref(), limit, offset, true).await {
        Ok(res) => Ok(res),
        Err(_) if pgr_q.is_some() => {
            list_projects_inner(pool, q, effective_fy, &available_years, pgr_q.as_deref(), limit, offset, false).await
        }
        Err(e) => Err(e),
    }
}

#[allow(clippy::too_many_arguments)]
async fn list_projects_inner(
    pool: &PgPool,
    q: &ProjectListQuery,
    effective_fy: Option<i32>,
    available_years: &[i32],
    pgr_q: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<ProjectListResponse> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let apply_filters = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE 1=1");
        if let Some(fy) = effective_fy {
            qb.push(" AND p.fiscal_year = ").push_bind(fy);
        }
        if let Some(m) = q.ministry.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND p.ministry = ").push_bind(m.to_string());
        }
        if let Some(b) = q.bureau.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND p.bureau = ").push_bind(b.to_string());
        }
        if let Some(fund) = q.is_fund {
            qb.push(" AND p.is_fund = ").push_bind(fund);
        }
        if let Some(kw) = pgr_q {
            qb.push(" AND (p.project_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR p.summary ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR p.purpose ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR p.ministry ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(")");
        }
    };

    let mut cqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT COUNT(*)::bigint FROM rs_projects p");
    apply_filters(&mut cqb);
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Project count failed: {e}")))?;

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            p.fiscal_year, p.project_id, p.ministry, p.bureau, p.division, p.project_name,
            p.initial_budget, p.supplementary_budget, p.carryover, p.total_budget,
            p.execution_amount, p.execution_rate, p.next_year_request, p.is_fund,
            COALESCE(d.cnt, 0)::bigint AS diagnostic_count
        FROM rs_projects p
        LEFT JOIN (
            SELECT fiscal_year, target_id, COUNT(*)::bigint AS cnt
            FROM diagnostics
            WHERE target_type = 'project'
            GROUP BY fiscal_year, target_id
        ) d ON d.fiscal_year = p.fiscal_year AND d.target_id = p.project_id
        "#,
    );
    apply_filters(&mut qb);

    match q.sort.as_deref().unwrap_or("budget_desc") {
        "execution_desc" => qb.push(" ORDER BY p.execution_amount DESC, p.total_budget DESC"),
        "execution_rate_asc" => {
            qb.push(" ORDER BY p.execution_rate ASC NULLS LAST, p.total_budget DESC")
        }
        "name_asc" => qb.push(" ORDER BY p.project_name ASC, p.fiscal_year DESC"),
        _ => qb.push(" ORDER BY p.total_budget DESC, p.fiscal_year DESC, p.project_id ASC"),
    };

    qb.push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Project list query failed: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| ProjectListItem {
            fiscal_year: r.try_get("fiscal_year").unwrap_or(0),
            project_id: r.try_get("project_id").unwrap_or_default(),
            ministry: r.try_get("ministry").unwrap_or_default(),
            bureau: r.try_get("bureau").unwrap_or_default(),
            division: r.try_get("division").unwrap_or_default(),
            project_name: r.try_get("project_name").unwrap_or_default(),
            initial_budget: r.try_get("initial_budget").unwrap_or(0),
            supplementary_budget: r.try_get("supplementary_budget").unwrap_or(0),
            carryover: r.try_get("carryover").unwrap_or(0),
            total_budget: r.try_get("total_budget").unwrap_or(0),
            execution_amount: r.try_get("execution_amount").unwrap_or(0),
            execution_rate: r.try_get("execution_rate").ok().flatten(),
            next_year_request: r.try_get("next_year_request").unwrap_or(0),
            is_fund: r.try_get("is_fund").unwrap_or(false),
            diagnostic_count: r.try_get("diagnostic_count").unwrap_or(0),
        })
        .collect();

    Ok(ProjectListResponse {
        fiscal_year: effective_fy,
        available_years: available_years.to_vec(),
        total,
        items,
    })
}

pub async fn get_projects_tree(
    pool: &PgPool,
    fiscal_year: Option<i32>,
    is_fund: Option<bool>,
    q: Option<&str>,
) -> AppResult<ProjectTreeResponse> {
    let available_years = get_available_fiscal_years(pool).await?;
    let fy = fiscal_year
        .or_else(|| available_years.first().copied())
        .unwrap_or(0);

    let pgr_q = q.map(prepare_pgroonga_query).filter(|s| !s.is_empty());

    let rows = match fetch_tree_rows(pool, fy, is_fund, pgr_q.as_deref(), true).await {
        Ok(r) => r,
        Err(_) if pgr_q.is_some() => fetch_tree_rows(pool, fy, is_fund, pgr_q.as_deref(), false).await?,
        Err(e) => return Err(e),
    };

    #[derive(Default)]
    struct BureauAgg {
        total_budget: i64,
        total_execution: i64,
        projects: Vec<ProjectTreeLeaf>,
    }

    #[derive(Default)]
    struct MinistryAgg {
        total_budget: i64,
        total_execution: i64,
        bureaus: BTreeMap<String, BureauAgg>,
    }

    let mut min_map: BTreeMap<String, MinistryAgg> = BTreeMap::new();
    let mut total_projects = 0i64;
    let mut total_budget = 0i64;
    let mut total_execution = 0i64;

    for r in rows {
        let ministry: String = r.try_get("ministry").unwrap_or_default();
        let min_key = if ministry.is_empty() {
            "その他".to_string()
        } else {
            ministry
        };
        let bureau: String = r.try_get("bureau").unwrap_or_default();
        let bur_key = if bureau.is_empty() {
            "本省・直轄".to_string()
        } else {
            bureau
        };
        let tb: i64 = r.try_get("total_budget").unwrap_or(0);
        let ex: i64 = r.try_get("execution_amount").unwrap_or(0);

        total_projects += 1;
        total_budget += tb;
        total_execution += ex;

        let m_agg = min_map.entry(min_key).or_default();
        m_agg.total_budget += tb;
        m_agg.total_execution += ex;

        let b_agg = m_agg.bureaus.entry(bur_key).or_default();
        b_agg.total_budget += tb;
        b_agg.total_execution += ex;
        b_agg.projects.push(ProjectTreeLeaf {
            project_id: r.try_get("project_id").unwrap_or_default(),
            project_name: r.try_get("project_name").unwrap_or_default(),
            total_budget: tb,
            execution_rate: r.try_get("execution_rate").ok().flatten(),
            is_fund: r.try_get("is_fund").unwrap_or(false),
            diagnostic_count: r.try_get("diagnostic_count").unwrap_or(0),
        });
    }

    let mut ministries: Vec<ProjectTreeMinistry> = min_map
        .into_iter()
        .map(|(ministry, m_agg)| {
            let mut bureaus: Vec<ProjectTreeBureau> = m_agg
                .bureaus
                .into_iter()
                .map(|(bureau, mut b_agg)| {
                    b_agg.projects.sort_by(|a, b| {
                        b.total_budget
                            .cmp(&a.total_budget)
                            .then_with(|| a.project_id.cmp(&b.project_id))
                    });
                    ProjectTreeBureau {
                        bureau,
                        project_count: b_agg.projects.len() as i64,
                        total_budget: b_agg.total_budget,
                        total_execution: b_agg.total_execution,
                        projects: b_agg.projects,
                    }
                })
                .collect();
            bureaus.sort_by(|a, b| b.total_budget.cmp(&a.total_budget));
            let project_count: i64 = bureaus.iter().map(|b| b.project_count).sum();
            let execution_rate = if m_agg.total_budget > 0 && m_agg.total_execution > 0 {
                Some(
                    ((m_agg.total_execution as f64 / m_agg.total_budget as f64) * 1000.0).round()
                        / 10.0,
                )
            } else {
                None
            };
            ProjectTreeMinistry {
                ministry,
                project_count,
                total_budget: m_agg.total_budget,
                total_execution: m_agg.total_execution,
                execution_rate,
                bureaus,
            }
        })
        .collect();

    ministries.sort_by(|a, b| b.total_budget.cmp(&a.total_budget));

    Ok(ProjectTreeResponse {
        fiscal_year: fy,
        available_years,
        total_projects,
        total_budget,
        total_execution,
        ministries,
    })
}

async fn fetch_tree_rows(
    pool: &PgPool,
    fy: i32,
    is_fund: Option<bool>,
    pgr_q: Option<&str>,
    use_query_syntax: bool,
) -> AppResult<Vec<sqlx::postgres::PgRow>> {
    let op = if use_query_syntax { "&@~" } else { "&@" };
    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            p.project_id, p.ministry, p.bureau, p.project_name,
            p.total_budget, p.execution_amount, p.execution_rate, p.is_fund,
            COALESCE(d.cnt, 0)::bigint AS diagnostic_count
        FROM rs_projects p
        LEFT JOIN (
            SELECT fiscal_year, target_id, COUNT(*)::bigint AS cnt
            FROM diagnostics
            WHERE target_type = 'project'
            GROUP BY fiscal_year, target_id
        ) d ON d.fiscal_year = p.fiscal_year AND d.target_id = p.project_id
        WHERE p.fiscal_year = 
        "#,
    );
    qb.push_bind(fy);
    if let Some(fund) = is_fund {
        qb.push(" AND p.is_fund = ").push_bind(fund);
    }
    if let Some(kw) = pgr_q {
        qb.push(" AND (p.project_name ")
            .push(op)
            .push(" ")
            .push_bind(kw.to_string())
            .push(" OR p.ministry ")
            .push(op)
            .push(" ")
            .push_bind(kw.to_string())
            .push(" OR p.bureau ")
            .push(op)
            .push(" ")
            .push_bind(kw.to_string())
            .push(" OR p.summary ")
            .push(op)
            .push(" ")
            .push_bind(kw.to_string())
            .push(")");
    }

    qb.build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Project tree query failed: {e}")))
}

async fn resolve_project_fiscal_year(
    pool: &PgPool,
    project_id: &str,
    fiscal_year: Option<i32>,
) -> AppResult<i32> {
    if let Some(fy) = fiscal_year {
        return Ok(fy);
    }
    let latest: Option<i32> = sqlx::query_scalar(
        "SELECT MAX(fiscal_year) FROM rs_projects WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_one(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to lookup project year: {e}")))?;

    latest.ok_or_else(|| AppError::NotFound(format!("Project not found: {project_id}")))
}

pub async fn get_project_detail(
    pool: &PgPool,
    project_id: &str,
    fiscal_year: Option<i32>,
) -> AppResult<ProjectDetailResponse> {
    let fy = resolve_project_fiscal_year(pool, project_id, fiscal_year).await?;

    let prow = sqlx::query(
        r#"
        SELECT
            fiscal_year, project_id, ministry, bureau, division, project_name,
            start_year, end_year, summary, purpose, current_issue, budget_year,
            initial_budget, supplementary_budget, carryover, reserve_fund, total_budget,
            execution_amount, execution_rate, next_year_request, is_fund,
            account_category, implementation_method, related_laws_json, policy_tags_json
        FROM rs_projects
        WHERE fiscal_year = $1 AND project_id = $2
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load project: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Project not found: {project_id} (FY{fy})")))?;

    let project = ProjectDetail {
        fiscal_year: prow.try_get("fiscal_year").unwrap_or(fy),
        project_id: prow.try_get("project_id").unwrap_or_default(),
        ministry: prow.try_get("ministry").unwrap_or_default(),
        bureau: prow.try_get("bureau").unwrap_or_default(),
        division: prow.try_get("division").unwrap_or_default(),
        project_name: prow.try_get("project_name").unwrap_or_default(),
        start_year: prow.try_get("start_year").ok().flatten(),
        end_year: prow.try_get("end_year").ok().flatten(),
        summary: prow.try_get("summary").unwrap_or_default(),
        purpose: prow.try_get("purpose").unwrap_or_default(),
        current_issue: prow.try_get("current_issue").unwrap_or_default(),
        budget_year: prow.try_get("budget_year").ok().flatten(),
        initial_budget: prow.try_get("initial_budget").unwrap_or(0),
        supplementary_budget: prow.try_get("supplementary_budget").unwrap_or(0),
        carryover: prow.try_get("carryover").unwrap_or(0),
        reserve_fund: prow.try_get("reserve_fund").unwrap_or(0),
        total_budget: prow.try_get("total_budget").unwrap_or(0),
        execution_amount: prow.try_get("execution_amount").unwrap_or(0),
        execution_rate: prow.try_get("execution_rate").ok().flatten(),
        next_year_request: prow.try_get("next_year_request").unwrap_or(0),
        is_fund: prow.try_get("is_fund").unwrap_or(false),
        account_category: prow.try_get("account_category").unwrap_or_default(),
        implementation_method: prow.try_get("implementation_method").unwrap_or_default(),
        related_laws: parse_string_vec_json(
            prow.try_get::<Value, _>("related_laws_json")
                .unwrap_or(Value::Array(Vec::new())),
        ),
        policy_tags: parse_string_vec_json(
            prow.try_get::<Value, _>("policy_tags_json")
                .unwrap_or(Value::Array(Vec::new())),
        ),
    };

    // Fetch all available years, KPIs, expenditures, links, speeches, diagnostics in parallel
    let years_fut = sqlx::query(
        r#"
        SELECT fiscal_year, total_budget, execution_amount, execution_rate, next_year_request
        FROM rs_projects
        WHERE project_id = $1
        ORDER BY fiscal_year DESC
        "#,
    )
    .bind(project_id)
    .fetch_all(pool);

    let kpis_fut = sqlx::query(
        r#"
        SELECT id, fiscal_year, project_id, kpi_type, indicator_name, unit,
               target_year, target_value, actual_value, achievement_rate, note
        FROM rs_kpis
        WHERE fiscal_year = $1 AND project_id = $2
        ORDER BY id ASC
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_all(pool);

    let exp_fut = sqlx::query(
        r#"
        SELECT id, fiscal_year, project_id, block_id, block_name, recipient_name,
               corporate_number, location, amount, block_total_amount, contract_method,
               bidder_count, is_single_bid, expense_category, purpose, is_other_recipient
        FROM rs_expenditures
        WHERE fiscal_year = $1 AND project_id = $2
        ORDER BY amount DESC, id ASC
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_all(pool);

    let links_fut = sqlx::query(
        r#"
        SELECT from_block_id, from_block_name, to_block_id, to_block_name, amount, flow_type
        FROM rs_expenditure_links
        WHERE fiscal_year = $1 AND project_id = $2
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_all(pool);

    let speeches_fut = sqlx::query(
        r#"
        SELECT
            s.speech_id, s.issue_id, s.session_number, s.house, s.meeting_name, s.meeting_date,
            s.speaker, s.speaker_group, s.speaker_position,
            c.ref_label, c.snippet, c.confidence
        FROM cross_references c
        JOIN diet_speeches s ON s.speech_id = c.source_id
        WHERE c.source_type = 'speech' AND c.target_type = 'project' AND c.target_id = $1
        ORDER BY c.confidence DESC, s.meeting_date DESC
        LIMIT 30
        "#,
    )
    .bind(project_id)
    .fetch_all(pool);

    let diags_fut = sqlx::query(
        r#"
        SELECT id, rule_code, rule_label, severity, target_type, target_id,
               fiscal_year, ministry, project_name, title, detail, metrics_json
        FROM diagnostics
        WHERE target_type = 'project' AND target_id = $1 AND fiscal_year = $2
        ORDER BY CASE severity WHEN 'error' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END, rule_code
        "#,
    )
    .bind(project_id)
    .bind(fy)
    .fetch_all(pool);

    let (year_rows, kpi_rows, exp_rows, link_rows, speech_rows, diag_rows) = tokio::try_join!(
        years_fut,
        kpis_fut,
        exp_fut,
        links_fut,
        speeches_fut,
        diags_fut
    )
    .map_err(|e| AppError::Internal(format!("Failed to load project details: {e}")))?;

    let available_years: Vec<ProjectYearSummary> = year_rows
        .into_iter()
        .map(|r| ProjectYearSummary {
            fiscal_year: r.try_get("fiscal_year").unwrap_or(0),
            total_budget: r.try_get("total_budget").unwrap_or(0),
            execution_amount: r.try_get("execution_amount").unwrap_or(0),
            execution_rate: r.try_get("execution_rate").ok().flatten(),
            next_year_request: r.try_get("next_year_request").unwrap_or(0),
        })
        .collect();

    let kpis: Vec<KpiItem> = kpi_rows
        .into_iter()
        .map(|r| KpiItem {
            id: r.try_get("id").unwrap_or(0),
            fiscal_year: r.try_get("fiscal_year").unwrap_or(fy),
            project_id: r.try_get("project_id").unwrap_or_default(),
            kpi_type: r.try_get("kpi_type").unwrap_or_default(),
            indicator_name: r.try_get("indicator_name").unwrap_or_default(),
            unit: r.try_get("unit").unwrap_or_default(),
            target_year: r.try_get("target_year").ok().flatten(),
            target_value: r.try_get("target_value").unwrap_or_default(),
            actual_value: r.try_get("actual_value").unwrap_or_default(),
            achievement_rate: r.try_get("achievement_rate").ok().flatten(),
            note: r.try_get("note").unwrap_or_default(),
        })
        .collect();

    let expenditures: Vec<ExpenditureItem> = exp_rows
        .into_iter()
        .map(|r| ExpenditureItem {
            id: r.try_get("id").unwrap_or(0),
            fiscal_year: r.try_get("fiscal_year").unwrap_or(fy),
            project_id: r.try_get("project_id").unwrap_or_default(),
            block_id: r.try_get("block_id").unwrap_or_default(),
            block_name: r.try_get("block_name").unwrap_or_default(),
            recipient_name: r.try_get("recipient_name").unwrap_or_default(),
            corporate_number: r.try_get("corporate_number").unwrap_or_default(),
            location: r.try_get("location").unwrap_or_default(),
            amount: r.try_get("amount").unwrap_or(0),
            block_total_amount: r.try_get("block_total_amount").unwrap_or(0),
            contract_method: r.try_get("contract_method").unwrap_or_default(),
            bidder_count: r.try_get("bidder_count").ok().flatten(),
            is_single_bid: r.try_get("is_single_bid").unwrap_or(false),
            expense_category: r.try_get("expense_category").unwrap_or_default(),
            purpose: r.try_get("purpose").unwrap_or_default(),
            is_other_recipient: r.try_get("is_other_recipient").unwrap_or(false),
        })
        .collect();

    let exp_inputs: Vec<ExpenditureNodeInput> = expenditures
        .iter()
        .map(|e| ExpenditureNodeInput {
            block_id: e.block_id.clone(),
            block_name: e.block_name.clone(),
            recipient_name: e.recipient_name.clone(),
            corporate_number: e.corporate_number.clone(),
            amount: e.amount,
            block_total_amount: e.block_total_amount,
            contract_method: e.contract_method.clone(),
            bidder_count: e.bidder_count,
            is_single_bid: e.is_single_bid,
            expense_category: e.expense_category.clone(),
        })
        .collect();

    let link_inputs: Vec<ExpenditureLinkInput> = link_rows
        .into_iter()
        .map(|r| ExpenditureLinkInput {
            from_block_id: r.try_get("from_block_id").unwrap_or_default(),
            from_block_name: r.try_get("from_block_name").unwrap_or_default(),
            to_block_id: r.try_get("to_block_id").unwrap_or_default(),
            to_block_name: r.try_get("to_block_name").unwrap_or_default(),
            amount: r.try_get("amount").unwrap_or(0),
            flow_type: r.try_get("flow_type").unwrap_or_default(),
        })
        .collect();

    let graph = build_money_graph(&project.ministry, &project.project_name, &exp_inputs, &link_inputs);
    let total_exp_amt: i64 = expenditures.iter().map(|e| e.amount.max(0)).sum();
    let single_bid_count = expenditures.iter().filter(|e| e.is_single_bid).count() as i64;
    let single_bid_amount: i64 = expenditures
        .iter()
        .filter(|e| e.is_single_bid)
        .map(|e| e.amount.max(0))
        .sum();
    let unique_blocks: HashSet<&str> = expenditures
        .iter()
        .map(|e| e.block_id.as_str())
        .filter(|b| !b.is_empty())
        .collect();
    let unique_recipients: HashSet<&str> = expenditures
        .iter()
        .map(|e| {
            if !e.corporate_number.is_empty() {
                e.corporate_number.as_str()
            } else {
                e.recipient_name.as_str()
            }
        })
        .filter(|s| !s.is_empty())
        .collect();

    let expenditure_summary = ExpenditureSummary {
        total_amount: total_exp_amt,
        recipient_count: unique_recipients.len() as i64,
        block_count: unique_blocks.len().max(graph.block_count as usize) as i64,
        single_bid_count,
        single_bid_amount,
        single_bid_ratio: if total_exp_amt > 0 {
            Some(((single_bid_amount as f64 / total_exp_amt as f64) * 1000.0).round() / 1000.0)
        } else {
            None
        },
        max_subcontract_depth: graph.max_depth,
    };

    let related_speeches: Vec<RelatedSpeechRef> = speech_rows
        .into_iter()
        .map(|r| RelatedSpeechRef {
            speech_id: r.try_get("speech_id").unwrap_or_default(),
            issue_id: r.try_get("issue_id").unwrap_or_default(),
            session_number: r.try_get("session_number").unwrap_or(0),
            house: r.try_get("house").unwrap_or_default(),
            meeting_name: r.try_get("meeting_name").unwrap_or_default(),
            meeting_date: r.try_get("meeting_date").unwrap_or_default(),
            speaker: r.try_get("speaker").unwrap_or_default(),
            speaker_group: r.try_get("speaker_group").unwrap_or_default(),
            speaker_position: r.try_get("speaker_position").unwrap_or_default(),
            ref_label: r.try_get("ref_label").unwrap_or_default(),
            snippet: r.try_get("snippet").unwrap_or_default(),
            confidence: r.try_get("confidence").unwrap_or(0.0),
        })
        .collect();

    let diagnostics: Vec<DiagnosticItem> = diag_rows
        .into_iter()
        .map(|r| DiagnosticItem {
            id: r.try_get("id").unwrap_or_default(),
            rule_code: r.try_get("rule_code").unwrap_or_default(),
            rule_label: r.try_get("rule_label").unwrap_or_default(),
            severity: r.try_get("severity").unwrap_or_default(),
            target_type: r.try_get("target_type").unwrap_or_default(),
            target_id: r.try_get("target_id").unwrap_or_default(),
            fiscal_year: r.try_get("fiscal_year").unwrap_or(fy),
            ministry: r.try_get("ministry").unwrap_or_default(),
            project_name: r.try_get("project_name").unwrap_or_default(),
            title: r.try_get("title").unwrap_or_default(),
            detail: r.try_get("detail").unwrap_or_default(),
            metrics: r
                .try_get::<Value, _>("metrics_json")
                .unwrap_or_else(|_| Value::Object(Default::default())),
        })
        .collect();

    Ok(ProjectDetailResponse {
        project,
        available_years,
        kpis,
        expenditures,
        expenditure_summary,
        related_speeches,
        diagnostics,
    })
}

pub async fn get_project_money_graph(
    pool: &PgPool,
    project_id: &str,
    fiscal_year: Option<i32>,
) -> AppResult<MoneyGraphResponse> {
    let fy = resolve_project_fiscal_year(pool, project_id, fiscal_year).await?;

    let prow = sqlx::query(
        r#"
        SELECT ministry, project_name, total_budget, execution_amount, implementation_method
        FROM rs_projects
        WHERE fiscal_year = $1 AND project_id = $2
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load project: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Project not found: {project_id} (FY{fy})")))?;

    let ministry: String = prow.try_get("ministry").unwrap_or_default();
    let project_name: String = prow.try_get("project_name").unwrap_or_default();
    let total_budget: i64 = prow.try_get("total_budget").unwrap_or(0);
    let execution_amount: i64 = prow.try_get("execution_amount").unwrap_or(0);
    let impl_method: String = prow.try_get("implementation_method").unwrap_or_default();

    let exp_rows = sqlx::query(
        r#"
        SELECT block_id, block_name, recipient_name, corporate_number, amount,
               block_total_amount, contract_method, bidder_count, is_single_bid, expense_category
        FROM rs_expenditures
        WHERE fiscal_year = $1 AND project_id = $2
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load expenditures: {e}")))?;

    let link_rows = sqlx::query(
        r#"
        SELECT from_block_id, from_block_name, to_block_id, to_block_name, amount, flow_type
        FROM rs_expenditure_links
        WHERE fiscal_year = $1 AND project_id = $2
        "#,
    )
    .bind(fy)
    .bind(project_id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load links: {e}")))?;

    let exp_inputs: Vec<ExpenditureNodeInput> = exp_rows
        .into_iter()
        .map(|r| ExpenditureNodeInput {
            block_id: r.try_get("block_id").unwrap_or_default(),
            block_name: r.try_get("block_name").unwrap_or_default(),
            recipient_name: r.try_get("recipient_name").unwrap_or_default(),
            corporate_number: r.try_get("corporate_number").unwrap_or_default(),
            amount: r.try_get("amount").unwrap_or(0),
            block_total_amount: r.try_get("block_total_amount").unwrap_or(0),
            contract_method: r.try_get("contract_method").unwrap_or_default(),
            bidder_count: r.try_get("bidder_count").ok().flatten(),
            is_single_bid: r.try_get("is_single_bid").unwrap_or(false),
            expense_category: r.try_get("expense_category").unwrap_or_default(),
        })
        .collect();

    let link_inputs: Vec<ExpenditureLinkInput> = link_rows
        .into_iter()
        .map(|r| ExpenditureLinkInput {
            from_block_id: r.try_get("from_block_id").unwrap_or_default(),
            from_block_name: r.try_get("from_block_name").unwrap_or_default(),
            to_block_id: r.try_get("to_block_id").unwrap_or_default(),
            to_block_name: r.try_get("to_block_name").unwrap_or_default(),
            amount: r.try_get("amount").unwrap_or(0),
            flow_type: r.try_get("flow_type").unwrap_or_default(),
        })
        .collect();

    let analysis = build_money_graph(&ministry, &project_name, &exp_inputs, &link_inputs);

    let ministry_node_id = format!("ministry:{ministry}");
    let project_node_id = format!("project:{project_id}");

    let mut nodes: Vec<MoneyGraphApiNode> = Vec::with_capacity(analysis.nodes.len() + 1);
    nodes.push(MoneyGraphApiNode {
        id: ministry_node_id.clone(),
        kind: "ministry".to_string(),
        label: if ministry.is_empty() {
            "所管府省庁".to_string()
        } else {
            ministry.clone()
        },
        block_id: None,
        corporate_number: None,
        depth: 0,
        amount: total_budget,
        recipient_count: 0,
        single_bid_ratio: None,
        contract_method: None,
        top_recipients: Vec::new(),
    });

    let total_recips: i64 = analysis
        .nodes
        .iter()
        .filter(|n| n.node_type == "block")
        .map(|n| n.recipient_count as i64)
        .sum();
    nodes.push(MoneyGraphApiNode {
        id: project_node_id.clone(),
        kind: "project".to_string(),
        label: project_name.clone(),
        block_id: None,
        corporate_number: None,
        depth: 1,
        amount: if execution_amount > 0 {
            execution_amount
        } else {
            analysis.total_expenditure
        },
        recipient_count: total_recips,
        single_bid_ratio: if analysis.total_expenditure > 0 {
            Some((analysis.single_bid_ratio * 1000.0).round() / 1000.0)
        } else {
            None
        },
        contract_method: if impl_method.is_empty() {
            None
        } else {
            Some(impl_method)
        },
        top_recipients: Vec::new(),
    });

    for n in &analysis.nodes {
        if n.node_type == "ministry_root" {
            continue;
        }
        let top_cn = n
            .top_recipients
            .first()
            .map(|r| r.corporate_number.clone())
            .filter(|s| !s.is_empty());
        let top_cm = n
            .top_recipients
            .first()
            .map(|r| r.contract_method.clone())
            .filter(|s| !s.is_empty());

        nodes.push(MoneyGraphApiNode {
            id: format!("block:{}", n.block_id),
            kind: "block".to_string(),
            label: n.label.clone(),
            block_id: Some(n.block_id.clone()),
            corporate_number: top_cn,
            depth: n.depth + 1,
            amount: n.total_amount,
            recipient_count: n.recipient_count as i64,
            single_bid_ratio: if n.total_amount > 0 {
                Some((n.single_bid_ratio * 1000.0).round() / 1000.0)
            } else {
                None
            },
            contract_method: top_cm,
            top_recipients: n
                .top_recipients
                .iter()
                .map(|r| MoneyGraphApiRecipient {
                    recipient_name: r.recipient_name.clone(),
                    corporate_number: r.corporate_number.clone(),
                    amount: r.amount,
                    contract_method: r.contract_method.clone(),
                    is_single_bid: r.is_single_bid,
                })
                .collect(),
        });
    }

    let mut edges: Vec<MoneyGraphApiEdge> = Vec::with_capacity(analysis.edges.len() + 1);
    edges.push(MoneyGraphApiEdge {
        id: "e:ministry->project".to_string(),
        source: ministry_node_id,
        target: project_node_id.clone(),
        amount: if execution_amount > 0 {
            execution_amount
        } else {
            total_budget
        },
        flow_type: "予算執行".to_string(),
        is_subcontract: false,
    });

    for e in &analysis.edges {
        if e.source == "__ROOT__" {
            edges.push(MoneyGraphApiEdge {
                id: format!("e:project->{}", e.target),
                source: project_node_id.clone(),
                target: format!("block:{}", e.target),
                amount: e.amount,
                flow_type: e.flow_type.clone(),
                is_subcontract: false,
            });
        } else {
            edges.push(MoneyGraphApiEdge {
                id: format!("e:{}->{}", e.source, e.target),
                source: format!("block:{}", e.source),
                target: format!("block:{}", e.target),
                amount: e.amount,
                flow_type: e.flow_type.clone(),
                is_subcontract: true,
            });
        }
    }

    Ok(MoneyGraphResponse {
        project_id: project_id.to_string(),
        fiscal_year: fy,
        project_name,
        ministry,
        total_budget,
        execution_amount,
        max_depth: analysis.max_depth,
        nodes,
        edges,
    })
}

fn make_delta(from: i64, to: i64) -> NumericDelta {
    let (delta, delta_pct) = compute_numeric_delta(from, to);
    NumericDelta {
        from,
        to,
        delta,
        delta_pct,
    }
}

pub async fn get_project_diff(
    pool: &PgPool,
    project_id: &str,
    from_year: Option<i32>,
    to_year: Option<i32>,
) -> AppResult<ProjectDiffResponse> {
    let available_years: Vec<i32> = sqlx::query_scalar(
        "SELECT fiscal_year FROM rs_projects WHERE project_id = $1 ORDER BY fiscal_year DESC",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load project years: {e}")))?;

    if available_years.is_empty() {
        return Err(AppError::NotFound(format!("Project not found: {project_id}")));
    }

    let eff_to = to_year.unwrap_or(available_years[0]);
    let eff_from = from_year.unwrap_or_else(|| {
        available_years
            .iter()
            .copied()
            .find(|&y| y < eff_to)
            .unwrap_or(eff_to)
    });

    let load_proj = |fy: i32| async move {
        sqlx::query(
            r#"
            SELECT fiscal_year, project_name, summary, purpose, current_issue,
                   initial_budget, supplementary_budget, carryover, total_budget,
                   execution_amount, execution_rate, next_year_request
            FROM rs_projects
            WHERE fiscal_year = $1 AND project_id = $2
            "#,
        )
        .bind(fy)
        .bind(project_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to load diff project: {e}")))?
        .ok_or_else(|| AppError::NotFound(format!("Project {project_id} not found for FY{fy}")))
    };

    let (from_row, to_row) = tokio::try_join!(load_proj(eff_from), load_proj(eff_to))?;

    let from_name: String = from_row.try_get("project_name").unwrap_or_default();
    let to_name: String = to_row.try_get("project_name").unwrap_or_default();
    let from_sum: String = from_row.try_get("summary").unwrap_or_default();
    let to_sum: String = to_row.try_get("summary").unwrap_or_default();
    let from_purp: String = from_row.try_get("purpose").unwrap_or_default();
    let to_purp: String = to_row.try_get("purpose").unwrap_or_default();
    let from_iss: String = from_row.try_get("current_issue").unwrap_or_default();
    let to_iss: String = to_row.try_get("current_issue").unwrap_or_default();

    let from_project = ProjectDiffSnapshot {
        fiscal_year: eff_from,
        project_name: from_name.clone(),
        total_budget: from_row.try_get("total_budget").unwrap_or(0),
        execution_amount: from_row.try_get("execution_amount").unwrap_or(0),
        execution_rate: from_row.try_get("execution_rate").ok().flatten(),
    };
    let to_project = ProjectDiffSnapshot {
        fiscal_year: eff_to,
        project_name: to_name.clone(),
        total_budget: to_row.try_get("total_budget").unwrap_or(0),
        execution_amount: to_row.try_get("execution_amount").unwrap_or(0),
        execution_rate: to_row.try_get("execution_rate").ok().flatten(),
    };

    let budget_diff = BudgetDiffBlock {
        initial_budget: make_delta(
            from_row.try_get("initial_budget").unwrap_or(0),
            to_row.try_get("initial_budget").unwrap_or(0),
        ),
        supplementary_budget: make_delta(
            from_row.try_get("supplementary_budget").unwrap_or(0),
            to_row.try_get("supplementary_budget").unwrap_or(0),
        ),
        carryover: make_delta(
            from_row.try_get("carryover").unwrap_or(0),
            to_row.try_get("carryover").unwrap_or(0),
        ),
        total_budget: make_delta(from_project.total_budget, to_project.total_budget),
        execution_amount: make_delta(from_project.execution_amount, to_project.execution_amount),
        next_year_request: make_delta(
            from_row.try_get("next_year_request").unwrap_or(0),
            to_row.try_get("next_year_request").unwrap_or(0),
        ),
    };

    let text_diffs = ProjectTextDiffs {
        project_name: compute_text_field_diff(&from_name, &to_name),
        summary: compute_text_field_diff(&from_sum, &to_sum),
        purpose: compute_text_field_diff(&from_purp, &to_purp),
        current_issue: compute_text_field_diff(&from_iss, &to_iss),
    };

    // Diff KPIs by indicator_name
    let load_kpis = |fy: i32| async move {
        sqlx::query(
            "SELECT kpi_type, indicator_name, unit, target_value, actual_value, achievement_rate FROM rs_kpis WHERE fiscal_year = $1 AND project_id = $2",
        )
        .bind(fy)
        .bind(project_id)
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to load KPIs for diff: {e}")))
    };
    let (fk_rows, tk_rows) = tokio::try_join!(load_kpis(eff_from), load_kpis(eff_to))?;

    let mut from_kpis: BTreeMap<String, KpiDiffEntry> = BTreeMap::new();
    for r in fk_rows {
        let name: String = r.try_get("indicator_name").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        from_kpis.entry(name.clone()).or_insert(KpiDiffEntry {
            indicator_name: name,
            kpi_type: r.try_get("kpi_type").unwrap_or_default(),
            unit: r.try_get("unit").unwrap_or_default(),
            target_value: r.try_get("target_value").unwrap_or_default(),
            actual_value: r.try_get("actual_value").unwrap_or_default(),
            achievement_rate: r.try_get("achievement_rate").ok().flatten(),
        });
    }
    let mut to_kpis: BTreeMap<String, KpiDiffEntry> = BTreeMap::new();
    for r in tk_rows {
        let name: String = r.try_get("indicator_name").unwrap_or_default();
        if name.is_empty() {
            continue;
        }
        to_kpis.entry(name.clone()).or_insert(KpiDiffEntry {
            indicator_name: name,
            kpi_type: r.try_get("kpi_type").unwrap_or_default(),
            unit: r.try_get("unit").unwrap_or_default(),
            target_value: r.try_get("target_value").unwrap_or_default(),
            actual_value: r.try_get("actual_value").unwrap_or_default(),
            achievement_rate: r.try_get("achievement_rate").ok().flatten(),
        });
    }

    let mut kpi_diffs = KpiDiffs::default();
    for (name, fk) in &from_kpis {
        match to_kpis.get(name) {
            None => kpi_diffs.removed.push(fk.clone()),
            Some(tk) => {
                if fk.target_value == tk.target_value
                    && fk.actual_value == tk.actual_value
                    && fk.achievement_rate == tk.achievement_rate
                {
                    kpi_diffs.unchanged.push(tk.clone());
                } else {
                    kpi_diffs.modified.push(KpiDiffModified {
                        indicator_name: name.clone(),
                        from_target: fk.target_value.clone(),
                        to_target: tk.target_value.clone(),
                        from_actual: fk.actual_value.clone(),
                        to_actual: tk.actual_value.clone(),
                        from_achievement_rate: fk.achievement_rate,
                        to_achievement_rate: tk.achievement_rate,
                    });
                }
            }
        }
    }
    for (name, tk) in &to_kpis {
        if !from_kpis.contains_key(name) {
            kpi_diffs.added.push(tk.clone());
        }
    }

    // Diff Recipients aggregated by corporate_number (fallback recipient_name)
    let load_recips = |fy: i32| async move {
        sqlx::query(
            r#"
            SELECT corporate_number, recipient_name, COALESCE(SUM(amount), 0)::bigint AS amt
            FROM rs_expenditures
            WHERE fiscal_year = $1 AND project_id = $2
              AND (corporate_number <> '' OR recipient_name <> '')
            GROUP BY corporate_number, recipient_name
            "#,
        )
        .bind(fy)
        .bind(project_id)
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to load recipients for diff: {e}")))
    };
    let (fr_rows, tr_rows) = tokio::try_join!(load_recips(eff_from), load_recips(eff_to))?;

    let mut from_recips: HashMap<String, (String, String, i64)> = HashMap::new();
    for r in fr_rows {
        let cn: String = r.try_get("corporate_number").unwrap_or_default();
        let name: String = r.try_get("recipient_name").unwrap_or_default();
        let amt: i64 = r.try_get("amt").unwrap_or(0);
        let key = if !cn.is_empty() { cn.clone() } else { name.clone() };
        let e = from_recips.entry(key).or_insert((cn, name, 0));
        e.2 += amt;
    }
    let mut to_recips: HashMap<String, (String, String, i64)> = HashMap::new();
    for r in tr_rows {
        let cn: String = r.try_get("corporate_number").unwrap_or_default();
        let name: String = r.try_get("recipient_name").unwrap_or_default();
        let amt: i64 = r.try_get("amt").unwrap_or(0);
        let key = if !cn.is_empty() { cn.clone() } else { name.clone() };
        let e = to_recips.entry(key).or_insert((cn, name, 0));
        e.2 += amt;
    }

    let mut recipient_diffs = RecipientDiffs::default();
    for (k, (cn, name, famt)) in &from_recips {
        match to_recips.get(k) {
            None => recipient_diffs.removed.push(RecipientDiffEntry {
                corporate_number: cn.clone(),
                recipient_name: name.clone(),
                amount: *famt,
            }),
            Some((_, tname, tamt)) => {
                if famt != tamt {
                    recipient_diffs.changed.push(RecipientDiffChanged {
                        corporate_number: cn.clone(),
                        recipient_name: if tname.is_empty() {
                            name.clone()
                        } else {
                            tname.clone()
                        },
                        from_amount: *famt,
                        to_amount: *tamt,
                        delta: tamt - famt,
                    });
                }
            }
        }
    }
    for (k, (cn, name, tamt)) in &to_recips {
        if !from_recips.contains_key(k) {
            recipient_diffs.added.push(RecipientDiffEntry {
                corporate_number: cn.clone(),
                recipient_name: name.clone(),
                amount: *tamt,
            });
        }
    }
    recipient_diffs.added.sort_by(|a, b| b.amount.cmp(&a.amount));
    recipient_diffs.removed.sort_by(|a, b| b.amount.cmp(&a.amount));
    recipient_diffs
        .changed
        .sort_by(|a, b| b.delta.abs().cmp(&a.delta.abs()));

    Ok(ProjectDiffResponse {
        project_id: project_id.to_string(),
        from_year: eff_from,
        to_year: eff_to,
        available_years,
        from_project,
        to_project,
        budget_diff,
        text_diffs,
        kpi_diffs,
        recipient_diffs,
    })
}
