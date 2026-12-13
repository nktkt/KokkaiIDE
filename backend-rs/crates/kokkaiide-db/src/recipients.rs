//! Corporate-number Reverse Lookup (Find All References across ministries, years, projects & speeches).

use std::collections::{BTreeMap, HashMap};

use kokkaiide_models::{
    AppError, AppResult, ContractMethodBreakdown, DiagnosticItem, RecipientDetailResponse,
    RecipientListItem, RecipientListResponse, RecipientMinistryBreakdown, RecipientReferenceItem,
    RecipientSummary, RecipientYearBreakdown, RelatedSpeechRef,
};
use kokkaiide_parser::{build_money_graph, ExpenditureLinkInput, ExpenditureNodeInput};
use serde_json::Value;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::text_utils::prepare_pgroonga_query;

#[derive(Debug, Clone, Default)]
pub struct RecipientListQuery {
    pub q: Option<String>,
    pub fiscal_year: Option<i32>,
    pub ministry: Option<String>,
    pub only_single_bid: bool,
    pub sort: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list_recipients(
    pool: &PgPool,
    q: &RecipientListQuery,
) -> AppResult<RecipientListResponse> {
    let limit = q.limit.clamp(1, 200);
    let offset = q.offset.max(0);
    let pgr_q = q
        .q
        .as_deref()
        .map(prepare_pgroonga_query)
        .filter(|s| !s.is_empty());

    match list_recipients_inner(pool, q, pgr_q.as_deref(), limit, offset, true).await {
        Ok(res) => Ok(res),
        Err(_) if pgr_q.is_some() => {
            list_recipients_inner(pool, q, pgr_q.as_deref(), limit, offset, false).await
        }
        Err(e) => Err(e),
    }
}

async fn list_recipients_inner(
    pool: &PgPool,
    q: &RecipientListQuery,
    pgr_q: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<RecipientListResponse> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let apply_where = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE e.corporate_number <> ''");
        if let Some(fy) = q.fiscal_year {
            qb.push(" AND e.fiscal_year = ").push_bind(fy);
        }
        if let Some(m) = q.ministry.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND p.ministry = ").push_bind(m.to_string());
        }
        if q.only_single_bid {
            qb.push(" AND e.is_single_bid = TRUE");
        }
        if let Some(kw) = pgr_q {
            qb.push(" AND (e.recipient_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR e.corporate_number ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(")");
        }
    };

    let mut cqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT COUNT(DISTINCT e.corporate_number)::bigint
        FROM rs_expenditures e
        JOIN rs_projects p ON p.fiscal_year = e.fiscal_year AND p.project_id = e.project_id
        "#,
    );
    apply_where(&mut cqb);
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Recipient count failed: {e}")))?;

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            e.corporate_number,
            MAX(e.recipient_name) AS recipient_name,
            MAX(e.location) AS location,
            COALESCE(SUM(e.amount), 0)::bigint AS total_amount,
            COUNT(DISTINCT (e.fiscal_year, e.project_id))::bigint AS project_count,
            COUNT(DISTINCT p.ministry)::bigint AS ministry_count,
            ARRAY_AGG(DISTINCT p.ministry) FILTER (WHERE p.ministry <> '') AS ministries,
            COALESCE(SUM(CASE WHEN e.is_single_bid THEN e.amount ELSE 0 END), 0)::bigint AS single_bid_amount,
            ARRAY_AGG(DISTINCT e.fiscal_year ORDER BY e.fiscal_year DESC) AS fiscal_years
        FROM rs_expenditures e
        JOIN rs_projects p ON p.fiscal_year = e.fiscal_year AND p.project_id = e.project_id
        "#,
    );
    apply_where(&mut qb);
    qb.push(" GROUP BY e.corporate_number");

    match q.sort.as_deref().unwrap_or("amount_desc") {
        "projects_desc" => qb.push(" ORDER BY project_count DESC, total_amount DESC"),
        "single_bid_desc" => qb.push(" ORDER BY single_bid_amount DESC, total_amount DESC"),
        _ => qb.push(" ORDER BY total_amount DESC, project_count DESC"),
    };

    qb.push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Recipient list query failed: {e}")))?;

    let items = rows
        .into_iter()
        .map(|r| {
            let total_amount: i64 = r.try_get("total_amount").unwrap_or(0);
            let sb_amount: i64 = r.try_get("single_bid_amount").unwrap_or(0);
            let sb_ratio = if total_amount > 0 {
                Some(((sb_amount as f64 / total_amount as f64) * 1000.0).round() / 1000.0)
            } else {
                None
            };
            let mut ministries: Vec<String> = r.try_get("ministries").unwrap_or_default();
            ministries.sort();
            let fiscal_years: Vec<i32> = r.try_get("fiscal_years").unwrap_or_default();

            RecipientListItem {
                corporate_number: r.try_get("corporate_number").unwrap_or_default(),
                recipient_name: r.try_get("recipient_name").unwrap_or_default(),
                location: r.try_get("location").unwrap_or_default(),
                total_amount,
                project_count: r.try_get("project_count").unwrap_or(0),
                ministry_count: r.try_get("ministry_count").unwrap_or(0),
                ministries,
                single_bid_amount: sb_amount,
                single_bid_ratio: sb_ratio,
                fiscal_years,
            }
        })
        .collect();

    Ok(RecipientListResponse {
        fiscal_year: q.fiscal_year,
        total,
        items,
    })
}

pub async fn get_recipient_detail(
    pool: &PgPool,
    corporate_number: &str,
    fiscal_year: Option<i32>,
) -> AppResult<RecipientDetailResponse> {
    let all_rows = sqlx::query(
        r#"
        SELECT
            e.fiscal_year, e.project_id, e.block_id, e.block_name, e.recipient_name,
            e.location, e.amount, e.contract_method, e.bidder_count, e.is_single_bid,
            e.expense_category, e.purpose,
            p.project_name, p.ministry, p.bureau
        FROM rs_expenditures e
        JOIN rs_projects p ON p.fiscal_year = e.fiscal_year AND p.project_id = e.project_id
        WHERE e.corporate_number = $1
        ORDER BY e.fiscal_year DESC, e.amount DESC
        "#,
    )
    .bind(corporate_number)
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load recipient references: {e}")))?;

    if all_rows.is_empty() {
        return Err(AppError::NotFound(format!(
            "Recipient not found for corporate_number: {corporate_number}"
        )));
    }

    // Collect names/aliases, location, year breakdown, and filtered summary
    let mut name_counts: HashMap<String, i64> = HashMap::new();
    let mut location = String::new();
    let mut year_agg: BTreeMap<i32, (i64, std::collections::HashSet<String>, std::collections::HashSet<String>)> =
        BTreeMap::new();

    // Summary aggregates (respect optional fiscal_year filter for references & ministry breakdown)
    let mut total_amount = 0i64;
    let mut single_bid_count = 0i64;
    let mut single_bid_amount = 0i64;
    let mut record_count = 0i64;
    let mut unique_projects: std::collections::HashSet<(i32, String)> =
        std::collections::HashSet::new();
    let mut unique_ministries: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut method_map: HashMap<String, (i64, i64)> = HashMap::new();
    let mut ministry_map: HashMap<String, (i64, std::collections::HashSet<(i32, String)>, i64)> =
        HashMap::new();

    // Collect distinct (fy, project_id) to compute subcontract depth for references
    let mut ref_proj_keys: std::collections::HashSet<(i32, String)> =
        std::collections::HashSet::new();

    struct RawRef {
        fiscal_year: i32,
        project_id: String,
        project_name: String,
        ministry: String,
        bureau: String,
        block_id: String,
        block_name: String,
        amount: i64,
        contract_method: String,
        bidder_count: Option<i32>,
        is_single_bid: bool,
        expense_category: String,
        purpose: String,
    }
    let mut filtered_refs: Vec<RawRef> = Vec::new();

    for r in &all_rows {
        let fy: i32 = r.try_get("fiscal_year").unwrap_or(0);
        let pid: String = r.try_get("project_id").unwrap_or_default();
        let rname: String = r.try_get("recipient_name").unwrap_or_default();
        let loc: String = r.try_get("location").unwrap_or_default();
        let amt: i64 = r.try_get("amount").unwrap_or(0);
        let ministry: String = r.try_get("ministry").unwrap_or_default();
        let cm: String = r.try_get("contract_method").unwrap_or_default();
        let is_sb: bool = r.try_get("is_single_bid").unwrap_or(false);

        if !rname.is_empty() {
            *name_counts.entry(rname).or_insert(0) += 1;
        }
        if location.is_empty() && !loc.is_empty() {
            location = loc;
        }

        let ya = year_agg.entry(fy).or_default();
        ya.0 += amt.max(0);
        ya.1.insert(pid.clone());
        if !ministry.is_empty() {
            ya.2.insert(ministry.clone());
        }

        if let Some(target_fy) = fiscal_year {
            if fy != target_fy {
                continue;
            }
        }

        total_amount += amt.max(0);
        record_count += 1;
        unique_projects.insert((fy, pid.clone()));
        if !ministry.is_empty() {
            unique_ministries.insert(ministry.clone());
        }
        if is_sb {
            single_bid_count += 1;
            single_bid_amount += amt.max(0);
        }
        let cm_key = if cm.is_empty() {
            "その他・不明".to_string()
        } else {
            cm.clone()
        };
        let mc = method_map.entry(cm_key).or_insert((0, 0));
        mc.0 += 1;
        mc.1 += amt.max(0);

        let min_key = if ministry.is_empty() {
            "その他".to_string()
        } else {
            ministry.clone()
        };
        let ma = ministry_map.entry(min_key).or_default();
        ma.0 += amt.max(0);
        ma.1.insert((fy, pid.clone()));
        if is_sb {
            ma.2 += amt.max(0);
        }

        ref_proj_keys.insert((fy, pid.clone()));
        filtered_refs.push(RawRef {
            fiscal_year: fy,
            project_id: pid,
            project_name: r.try_get("project_name").unwrap_or_default(),
            ministry,
            bureau: r.try_get("bureau").unwrap_or_default(),
            block_id: r.try_get("block_id").unwrap_or_default(),
            block_name: r.try_get("block_name").unwrap_or_default(),
            amount: amt,
            contract_method: cm,
            bidder_count: r.try_get("bidder_count").ok().flatten(),
            is_single_bid: is_sb,
            expense_category: r.try_get("expense_category").unwrap_or_default(),
            purpose: r.try_get("purpose").unwrap_or_default(),
        });
    }

    // Choose canonical recipient name (most frequent) + distinct aliases
    let mut names_sorted: Vec<(String, i64)> = name_counts.into_iter().collect();
    names_sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let recipient_name = names_sorted
        .first()
        .map(|(n, _)| n.clone())
        .unwrap_or_else(|| corporate_number.to_string());
    let aliases: Vec<String> = names_sorted
        .into_iter()
        .skip(1)
        .map(|(n, _)| n)
        .collect();

    // Compute exact block depths for referenced projects (capped at top 60 distinct projects for speed)
    let mut depth_lookup: HashMap<(i32, String, String), i32> = HashMap::new();
    let proj_ids: Vec<String> = ref_proj_keys
        .iter()
        .take(60)
        .map(|(_, pid)| pid.clone())
        .collect();
    if !proj_ids.is_empty() {
        let link_rows = sqlx::query(
            r#"
            SELECT fiscal_year, project_id, from_block_id, from_block_name,
                   to_block_id, to_block_name, amount, flow_type
            FROM rs_expenditure_links
            WHERE project_id = ANY($1)
            "#,
        )
        .bind(&proj_ids)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        let mut links_by_proj: HashMap<(i32, String), Vec<ExpenditureLinkInput>> = HashMap::new();
        for lr in link_rows {
            let fy: i32 = lr.try_get("fiscal_year").unwrap_or(0);
            let pid: String = lr.try_get("project_id").unwrap_or_default();
            if !ref_proj_keys.contains(&(fy, pid.clone())) {
                continue;
            }
            links_by_proj
                .entry((fy, pid))
                .or_default()
                .push(ExpenditureLinkInput {
                    from_block_id: lr.try_get("from_block_id").unwrap_or_default(),
                    from_block_name: lr.try_get("from_block_name").unwrap_or_default(),
                    to_block_id: lr.try_get("to_block_id").unwrap_or_default(),
                    to_block_name: lr.try_get("to_block_name").unwrap_or_default(),
                    amount: lr.try_get("amount").unwrap_or(0),
                    flow_type: lr.try_get("flow_type").unwrap_or_default(),
                });
        }
        for ((fy, pid), lnks) in links_by_proj {
            let g = build_money_graph("", &pid, &[] as &[ExpenditureNodeInput], &lnks);
            for node in g.nodes {
                if node.node_type == "block" {
                    depth_lookup.insert((fy, pid.clone(), node.block_id), node.depth);
                }
            }
        }
    }

    let references: Vec<RecipientReferenceItem> = filtered_refs
        .into_iter()
        .map(|rr| {
            let depth = *depth_lookup
                .get(&(rr.fiscal_year, rr.project_id.clone(), rr.block_id.clone()))
                .unwrap_or(&1);
            RecipientReferenceItem {
                fiscal_year: rr.fiscal_year,
                project_id: rr.project_id,
                project_name: rr.project_name,
                ministry: rr.ministry,
                bureau: rr.bureau,
                block_id: rr.block_id,
                block_name: rr.block_name,
                amount: rr.amount,
                contract_method: rr.contract_method,
                bidder_count: rr.bidder_count,
                is_single_bid: rr.is_single_bid,
                expense_category: rr.expense_category,
                purpose: rr.purpose,
                subcontract_depth: depth,
            }
        })
        .collect();

    let mut contract_methods: Vec<ContractMethodBreakdown> = method_map
        .into_iter()
        .map(|(method, (count, amount))| ContractMethodBreakdown {
            method,
            count,
            amount,
        })
        .collect();
    contract_methods.sort_by(|a, b| b.amount.cmp(&a.amount));

    let by_fiscal_year: Vec<RecipientYearBreakdown> = year_agg
        .into_iter()
        .rev()
        .map(|(fy, (amt, projs, mins))| RecipientYearBreakdown {
            fiscal_year: fy,
            total_amount: amt,
            project_count: projs.len() as i64,
            ministry_count: mins.len() as i64,
        })
        .collect();

    let mut by_ministry: Vec<RecipientMinistryBreakdown> = ministry_map
        .into_iter()
        .map(|(ministry, (amt, projs, sb))| RecipientMinistryBreakdown {
            ministry,
            total_amount: amt,
            project_count: projs.len() as i64,
            single_bid_amount: sb,
        })
        .collect();
    by_ministry.sort_by(|a, b| b.total_amount.cmp(&a.total_amount));

    // Related Diet speeches & diagnostics in parallel
    let speeches_fut = sqlx::query(
        r#"
        SELECT
            s.speech_id, s.issue_id, s.session_number, s.house, s.meeting_name, s.meeting_date,
            s.speaker, s.speaker_group, s.speaker_position,
            c.ref_label, c.snippet, c.confidence
        FROM cross_references c
        JOIN diet_speeches s ON s.speech_id = c.source_id
        WHERE c.source_type = 'speech' AND c.target_type = 'recipient' AND c.target_id = $1
        ORDER BY c.confidence DESC, s.meeting_date DESC
        LIMIT 30
        "#,
    )
    .bind(corporate_number)
    .fetch_all(pool);

    let diags_fut = sqlx::query(
        r#"
        SELECT id, rule_code, rule_label, severity, target_type, target_id,
               fiscal_year, ministry, project_name, title, detail, metrics_json
        FROM diagnostics
        WHERE target_type = 'recipient' AND target_id = $1
        ORDER BY fiscal_year DESC, CASE severity WHEN 'error' THEN 0 WHEN 'warning' THEN 1 ELSE 2 END
        "#,
    )
    .bind(corporate_number)
    .fetch_all(pool);

    let (speech_rows, diag_rows) = tokio::try_join!(speeches_fut, diags_fut)
        .map_err(|e| AppError::Internal(format!("Failed to load recipient context: {e}")))?;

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

    let summary = RecipientSummary {
        total_amount,
        project_count: unique_projects.len() as i64,
        ministry_count: unique_ministries.len() as i64,
        record_count,
        single_bid_count,
        single_bid_amount,
        single_bid_ratio: if total_amount > 0 {
            Some(((single_bid_amount as f64 / total_amount as f64) * 1000.0).round() / 1000.0)
        } else {
            None
        },
        contract_methods,
    };

    Ok(RecipientDetailResponse {
        corporate_number: corporate_number.to_string(),
        recipient_name,
        aliases,
        location,
        summary,
        by_fiscal_year,
        by_ministry,
        references,
        related_speeches,
        diagnostics,
    })
}
