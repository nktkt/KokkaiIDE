//! PGroonga 4 Unified Full-Text Search across RS Projects, Diet Speeches, Recipients,
//! Diet Questions/Answers, and MOF Budgets.

use std::time::Instant;

use kokkaiide_models::{
    AppError, AppResult, SearchBudgetHit, SearchProjectHit, SearchQuestionHit, SearchRecipientHit,
    SearchResponse, SearchResults, SearchSpeechHit, SearchTotals,
};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::text_utils::{
    make_fallback_snippet, prepare_pgroonga_query, split_query_tokens, transform_pgroonga_snippets,
};

#[derive(Debug, Clone, Default)]
pub struct SearchParams {
    pub q: String,
    pub scope: String,
    pub fiscal_year: Option<i32>,
    pub ministry: Option<String>,
    pub house: Option<String>,
    pub limit: Option<i64>,
    pub offset: i64,
}

pub async fn unified_search(pool: &PgPool, params: &SearchParams) -> AppResult<SearchResponse> {
    let started = Instant::now();
    let scope_norm = if params.scope.trim().is_empty() {
        "all"
    } else {
        params.scope.trim()
    };

    if !matches!(
        scope_norm,
        "all" | "projects" | "speeches" | "recipients" | "questions" | "budgets"
    ) {
        return Err(AppError::BadRequest(
            "scope must be one of 'all', 'projects', 'speeches', 'recipients', 'questions', 'budgets'"
                .to_string(),
        ));
    }

    let raw_q = params.q.trim();
    if raw_q.is_empty() {
        return Ok(SearchResponse {
            query: String::new(),
            scope: scope_norm.to_string(),
            latency_ms: started.elapsed().as_millis() as u64,
            total: 0,
            totals: SearchTotals::default(),
            results: SearchResults::default(),
        });
    }

    let pgr_q = prepare_pgroonga_query(raw_q);
    let tokens = split_query_tokens(&pgr_q);
    let offset = params.offset.max(0);
    let eff_limit = match scope_norm {
        "all" => params.limit.unwrap_or(8).clamp(1, 100),
        _ => params.limit.unwrap_or(25).clamp(1, 100),
    };
    let ministry = params.ministry.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let house = params.house.as_deref().map(str::trim).filter(|s| !s.is_empty());

    let mut totals = SearchTotals::default();
    let mut results = SearchResults::default();

    match scope_norm {
        "projects" => {
            let (cnt, hits) =
                search_projects(pool, &pgr_q, &tokens, params.fiscal_year, ministry, eff_limit, offset)
                    .await?;
            totals.projects = cnt;
            results.projects = hits;
        }
        "speeches" => {
            let (cnt, hits) = search_speeches(pool, &pgr_q, &tokens, house, eff_limit, offset).await?;
            totals.speeches = cnt;
            results.speeches = hits;
        }
        "recipients" => {
            let (cnt, hits) = search_recipients(
                pool,
                &pgr_q,
                &tokens,
                params.fiscal_year,
                ministry,
                eff_limit,
                offset,
            )
            .await?;
            totals.recipients = cnt;
            results.recipients = hits;
        }
        "questions" => {
            let (cnt, hits) = search_questions(pool, &pgr_q, &tokens, house, eff_limit, offset).await?;
            totals.questions = cnt;
            results.questions = hits;
        }
        "budgets" => {
            let (cnt, hits) =
                search_budgets(pool, &pgr_q, &tokens, params.fiscal_year, ministry, eff_limit, offset)
                    .await?;
            totals.budgets = cnt;
            results.budgets = hits;
        }
        _ => {
            let (proj_res, speech_res, recip_res, q_res, bud_res) = tokio::try_join!(
                search_projects(pool, &pgr_q, &tokens, params.fiscal_year, ministry, eff_limit, 0),
                search_speeches(pool, &pgr_q, &tokens, house, eff_limit, 0),
                search_recipients(pool, &pgr_q, &tokens, params.fiscal_year, ministry, eff_limit, 0),
                search_questions(pool, &pgr_q, &tokens, house, eff_limit, 0),
                search_budgets(pool, &pgr_q, &tokens, params.fiscal_year, ministry, eff_limit, 0),
            )?;
            totals.projects = proj_res.0;
            results.projects = proj_res.1;
            totals.speeches = speech_res.0;
            results.speeches = speech_res.1;
            totals.recipients = recip_res.0;
            results.recipients = recip_res.1;
            totals.questions = q_res.0;
            results.questions = q_res.1;
            totals.budgets = bud_res.0;
            results.budgets = bud_res.1;
        }
    }

    let total = totals.projects + totals.speeches + totals.recipients + totals.questions + totals.budgets;

    Ok(SearchResponse {
        query: raw_q.to_string(),
        scope: scope_norm.to_string(),
        latency_ms: started.elapsed().as_millis() as u64,
        total,
        totals,
        results,
    })
}

pub async fn search_projects(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    fiscal_year: Option<i32>,
    ministry: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(i64, Vec<SearchProjectHit>)> {
    match search_projects_inner(pool, pgr_q, tokens, fiscal_year, ministry, limit, offset, true).await
    {
        Ok(v) => Ok(v),
        Err(_) => {
            search_projects_inner(pool, pgr_q, tokens, fiscal_year, ministry, limit, offset, false)
                .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn search_projects_inner(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    fiscal_year: Option<i32>,
    ministry: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<(i64, Vec<SearchProjectHit>)> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let mut cqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        "SELECT COUNT(*)::bigint FROM rs_projects WHERE (project_name ",
    );
    cqb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR summary ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR purpose ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR ministry ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(fy) = fiscal_year {
        cqb.push(" AND fiscal_year = ").push_bind(fy);
    }
    if let Some(m) = ministry {
        cqb.push(" AND ministry = ").push_bind(m);
    }
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Project search count failed: {e}")))?;

    if total == 0 {
        return Ok((0, Vec::new()));
    }

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            fiscal_year, project_id, ministry, bureau, project_name,
            total_budget, execution_amount, execution_rate, is_fund,
            summary, purpose,
            pgroonga_score(tableoid, ctid)::double precision AS score,
            pgroonga_snippet_html(
                CASE WHEN summary <> '' THEN summary ELSE purpose END,
                pgroonga_query_extract_keywords(
        "#,
    );
    qb.push_bind(pgr_q)
        .push(")) AS snips FROM rs_projects WHERE (project_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR summary ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR purpose ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR ministry ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(fy) = fiscal_year {
        qb.push(" AND fiscal_year = ").push_bind(fy);
    }
    if let Some(m) = ministry {
        qb.push(" AND ministry = ").push_bind(m);
    }
    qb.push(" ORDER BY score DESC, fiscal_year DESC, total_budget DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Project search failed: {e}")))?;

    let hits = rows
        .into_iter()
        .map(|r| {
            let snips: Vec<String> = r.try_get("snips").unwrap_or_default();
            let summary: String = r.try_get("summary").unwrap_or_default();
            let purpose: String = r.try_get("purpose").unwrap_or_default();
            let pname: String = r.try_get("project_name").unwrap_or_default();
            let snippet_html = transform_pgroonga_snippets(&snips).unwrap_or_else(|| {
                let src = if !summary.is_empty() {
                    summary.as_str()
                } else if !purpose.is_empty() {
                    purpose.as_str()
                } else {
                    pname.as_str()
                };
                make_fallback_snippet(src, tokens, 60)
            });

            SearchProjectHit {
                fiscal_year: r.try_get("fiscal_year").unwrap_or(0),
                project_id: r.try_get("project_id").unwrap_or_default(),
                ministry: r.try_get("ministry").unwrap_or_default(),
                bureau: r.try_get("bureau").unwrap_or_default(),
                project_name: pname,
                total_budget: r.try_get("total_budget").unwrap_or(0),
                execution_amount: r.try_get("execution_amount").unwrap_or(0),
                execution_rate: r.try_get("execution_rate").ok().flatten(),
                is_fund: r.try_get("is_fund").unwrap_or(false),
                snippet_html,
                score: r.try_get("score").unwrap_or(0.0),
            }
        })
        .collect();

    Ok((total, hits))
}

pub async fn search_speeches(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    house: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(i64, Vec<SearchSpeechHit>)> {
    match search_speeches_inner(pool, pgr_q, tokens, house, limit, offset, true).await {
        Ok(v) => Ok(v),
        Err(_) => search_speeches_inner(pool, pgr_q, tokens, house, limit, offset, false).await,
    }
}

async fn search_speeches_inner(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    house: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<(i64, Vec<SearchSpeechHit>)> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let mut cqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        "SELECT COUNT(*)::bigint FROM diet_speeches WHERE (speech_text ",
    );
    cqb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR speaker ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR meeting_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(h) = house {
        cqb.push(" AND house = ").push_bind(h);
    }
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Speech search count failed: {e}")))?;

    if total == 0 {
        return Ok((0, Vec::new()));
    }

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            speech_id, issue_id, session_number, house, meeting_name, meeting_date,
            speaker, speaker_group, speaker_position, speech_text,
            pgroonga_score(tableoid, ctid)::double precision AS score,
            pgroonga_snippet_html(speech_text, pgroonga_query_extract_keywords(
        "#,
    );
    qb.push_bind(pgr_q)
        .push(")) AS snips FROM diet_speeches WHERE (speech_text ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR speaker ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR meeting_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(h) = house {
        qb.push(" AND house = ").push_bind(h);
    }
    qb.push(" ORDER BY score DESC, meeting_date DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Speech search failed: {e}")))?;

    let hits = rows
        .into_iter()
        .map(|r| {
            let snips: Vec<String> = r.try_get("snips").unwrap_or_default();
            let full_text: String = r.try_get("speech_text").unwrap_or_default();
            let snippet_html = transform_pgroonga_snippets(&snips)
                .unwrap_or_else(|| make_fallback_snippet(&full_text, tokens, 70));

            SearchSpeechHit {
                speech_id: r.try_get("speech_id").unwrap_or_default(),
                issue_id: r.try_get("issue_id").unwrap_or_default(),
                session_number: r.try_get("session_number").unwrap_or(0),
                house: r.try_get("house").unwrap_or_default(),
                meeting_name: r.try_get("meeting_name").unwrap_or_default(),
                meeting_date: r.try_get("meeting_date").unwrap_or_default(),
                speaker: r.try_get("speaker").unwrap_or_default(),
                speaker_group: r.try_get("speaker_group").unwrap_or_default(),
                speaker_position: r.try_get("speaker_position").unwrap_or_default(),
                snippet_html,
                score: r.try_get("score").unwrap_or(0.0),
            }
        })
        .collect();

    Ok((total, hits))
}

pub async fn search_recipients(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    fiscal_year: Option<i32>,
    ministry: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(i64, Vec<SearchRecipientHit>)> {
    match search_recipients_inner(pool, pgr_q, tokens, fiscal_year, ministry, limit, offset, true)
        .await
    {
        Ok(v) => Ok(v),
        Err(_) => {
            search_recipients_inner(pool, pgr_q, tokens, fiscal_year, ministry, limit, offset, false)
                .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn search_recipients_inner(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    fiscal_year: Option<i32>,
    ministry: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<(i64, Vec<SearchRecipientHit>)> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let mut cqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT COUNT(DISTINCT e.corporate_number)::bigint
        FROM rs_expenditures e
        JOIN rs_projects p ON p.fiscal_year = e.fiscal_year AND p.project_id = e.project_id
        WHERE e.corporate_number <> ''
          AND (e.recipient_name 
        "#,
    );
    cqb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR e.corporate_number ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR e.block_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR e.purpose ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(fy) = fiscal_year {
        cqb.push(" AND e.fiscal_year = ").push_bind(fy);
    }
    if let Some(m) = ministry {
        cqb.push(" AND p.ministry = ").push_bind(m);
    }

    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Recipient search count failed: {e}")))?;

    if total == 0 {
        return Ok((0, Vec::new()));
    }

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            e.corporate_number,
            MAX(e.recipient_name) AS recipient_name,
            COALESCE(SUM(e.amount), 0)::bigint AS total_amount,
            COUNT(DISTINCT (e.fiscal_year, e.project_id))::bigint AS project_count,
            COUNT(DISTINCT p.ministry)::bigint AS ministry_count,
            ARRAY_AGG(DISTINCT p.ministry) FILTER (WHERE p.ministry <> '') AS ministries,
            COALESCE(SUM(CASE WHEN e.is_single_bid THEN e.amount ELSE 0 END), 0)::bigint AS single_bid_amount,
            MAX(COALESCE(NULLIF(e.purpose, ''), e.block_name)) AS sample_purpose,
            MAX(pgroonga_score(e.tableoid, e.ctid))::double precision AS score
        FROM rs_expenditures e
        JOIN rs_projects p ON p.fiscal_year = e.fiscal_year AND p.project_id = e.project_id
        WHERE e.corporate_number <> ''
          AND (e.recipient_name 
        "#,
    );
    qb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR e.corporate_number ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR e.block_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR e.purpose ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(fy) = fiscal_year {
        qb.push(" AND e.fiscal_year = ").push_bind(fy);
    }
    if let Some(m) = ministry {
        qb.push(" AND p.ministry = ").push_bind(m);
    }
    qb.push(
        " GROUP BY e.corporate_number ORDER BY score DESC, total_amount DESC LIMIT ",
    )
    .push_bind(limit)
    .push(" OFFSET ")
    .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Recipient search failed: {e}")))?;

    let hits = rows
        .into_iter()
        .map(|r| {
            let total_amount: i64 = r.try_get("total_amount").unwrap_or(0);
            let sb_amount: i64 = r.try_get("single_bid_amount").unwrap_or(0);
            let sb_ratio = if total_amount > 0 {
                Some(((sb_amount as f64 / total_amount as f64) * 1000.0).round() / 1000.0)
            } else {
                None
            };
            let recipient_name: String = r.try_get("recipient_name").unwrap_or_default();
            let sample_purpose: String = r.try_get("sample_purpose").unwrap_or_default();
            let snippet_src = if !sample_purpose.is_empty() {
                format!("{recipient_name} — {sample_purpose}")
            } else {
                recipient_name.clone()
            };
            let mut ministries: Vec<String> = r.try_get("ministries").unwrap_or_default();
            ministries.sort();

            SearchRecipientHit {
                corporate_number: r.try_get("corporate_number").unwrap_or_default(),
                recipient_name,
                total_amount,
                project_count: r.try_get("project_count").unwrap_or(0),
                ministry_count: r.try_get("ministry_count").unwrap_or(0),
                ministries,
                single_bid_ratio: sb_ratio,
                snippet_html: make_fallback_snippet(&snippet_src, tokens, 60),
                score: r.try_get("score").unwrap_or(0.0),
            }
        })
        .collect();

    Ok((total, hits))
}

pub async fn search_questions(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    house: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(i64, Vec<SearchQuestionHit>)> {
    match search_questions_inner(pool, pgr_q, tokens, house, limit, offset, true).await {
        Ok(v) => Ok(v),
        Err(_) => search_questions_inner(pool, pgr_q, tokens, house, limit, offset, false).await,
    }
}

async fn search_questions_inner(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    house: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<(i64, Vec<SearchQuestionHit>)> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let mut cqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        "SELECT COUNT(*)::bigint FROM diet_questions WHERE (title ",
    );
    cqb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR question_text ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR answer_text ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR submitter ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(h) = house {
        cqb.push(" AND house = ").push_bind(h);
    }
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Question search count failed: {e}")))?;

    if total == 0 {
        return Ok((0, Vec::new()));
    }

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            question_id, session_number, house, question_number, title, submitter,
            submitted_date, answered_date, question_text, answer_text,
            pgroonga_score(tableoid, ctid)::double precision AS score,
            pgroonga_snippet_html(
                CASE WHEN question_text <> '' THEN question_text ELSE answer_text END,
                pgroonga_query_extract_keywords(
        "#,
    );
    qb.push_bind(pgr_q)
        .push(")) AS snips FROM diet_questions WHERE (title ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR question_text ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR answer_text ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR submitter ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(h) = house {
        qb.push(" AND house = ").push_bind(h);
    }
    qb.push(" ORDER BY score DESC, submitted_date DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Question search failed: {e}")))?;

    let hits = rows
        .into_iter()
        .map(|r| {
            let snips: Vec<String> = r.try_get("snips").unwrap_or_default();
            let qtxt: String = r.try_get("question_text").unwrap_or_default();
            let atxt: String = r.try_get("answer_text").unwrap_or_default();
            let title: String = r.try_get("title").unwrap_or_default();
            let snippet_html = transform_pgroonga_snippets(&snips).unwrap_or_else(|| {
                let src = if !qtxt.is_empty() {
                    qtxt.as_str()
                } else if !atxt.is_empty() {
                    atxt.as_str()
                } else {
                    title.as_str()
                };
                make_fallback_snippet(src, tokens, 60)
            });

            SearchQuestionHit {
                question_id: r.try_get("question_id").unwrap_or_default(),
                session_number: r.try_get("session_number").unwrap_or(0),
                house: r.try_get("house").unwrap_or_default(),
                question_number: r.try_get("question_number").unwrap_or(0),
                title,
                submitter: r.try_get("submitter").unwrap_or_default(),
                submitted_date: r.try_get("submitted_date").unwrap_or_default(),
                answered_date: r.try_get("answered_date").unwrap_or_default(),
                snippet_html,
                score: r.try_get("score").unwrap_or(0.0),
            }
        })
        .collect();

    Ok((total, hits))
}

pub async fn search_budgets(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    fiscal_year: Option<i32>,
    ministry: Option<&str>,
    limit: i64,
    offset: i64,
) -> AppResult<(i64, Vec<SearchBudgetHit>)> {
    match search_budgets_inner(pool, pgr_q, tokens, fiscal_year, ministry, limit, offset, true).await
    {
        Ok(v) => Ok(v),
        Err(_) => {
            search_budgets_inner(pool, pgr_q, tokens, fiscal_year, ministry, limit, offset, false)
                .await
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn search_budgets_inner(
    pool: &PgPool,
    pgr_q: &str,
    tokens: &[String],
    fiscal_year: Option<i32>,
    ministry: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<(i64, Vec<SearchBudgetHit>)> {
    let op = if use_query_syntax { "&@~" } else { "&@" };

    let mut cqb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        "SELECT COUNT(*)::bigint FROM mof_budgets WHERE (ministry ",
    );
    cqb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR organization ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR item_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR subitem_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(fy) = fiscal_year {
        cqb.push(" AND fiscal_year = ").push_bind(fy);
    }
    if let Some(m) = ministry {
        cqb.push(" AND ministry = ").push_bind(m);
    }
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Budget search count failed: {e}")))?;

    if total == 0 {
        return Ok((0, Vec::new()));
    }

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            id, fiscal_year, budget_type, account_type, ministry, organization,
            item_name, subitem_name, amount, prev_amount, diff_amount,
            pgroonga_score(tableoid, ctid)::double precision AS score
        FROM mof_budgets
        WHERE (ministry 
        "#,
    );
    qb.push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR organization ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR item_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(" OR subitem_name ")
        .push(op)
        .push(" ")
        .push_bind(pgr_q)
        .push(")");
    if let Some(fy) = fiscal_year {
        qb.push(" AND fiscal_year = ").push_bind(fy);
    }
    if let Some(m) = ministry {
        qb.push(" AND ministry = ").push_bind(m);
    }
    qb.push(" ORDER BY score DESC, fiscal_year DESC, amount DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Budget search failed: {e}")))?;

    let hits = rows
        .into_iter()
        .map(|r| {
            let ministry: String = r.try_get("ministry").unwrap_or_default();
            let org: String = r.try_get("organization").unwrap_or_default();
            let item: String = r.try_get("item_name").unwrap_or_default();
            let sub: String = r.try_get("subitem_name").unwrap_or_default();
            let combo = format!("{ministry} {org} {item} {sub}");

            SearchBudgetHit {
                id: r.try_get("id").unwrap_or(0),
                fiscal_year: r.try_get("fiscal_year").unwrap_or(0),
                budget_type: r.try_get("budget_type").unwrap_or_default(),
                account_type: r.try_get("account_type").unwrap_or_default(),
                ministry,
                organization: org,
                item_name: item,
                subitem_name: sub,
                amount: r.try_get("amount").unwrap_or(0),
                prev_amount: r.try_get("prev_amount").unwrap_or(0),
                diff_amount: r.try_get("diff_amount").unwrap_or(0),
                snippet_html: make_fallback_snippet(&combo, tokens, 60),
                score: r.try_get("score").unwrap_or(0.0),
            }
        })
        .collect();

    Ok((total, hits))
}
