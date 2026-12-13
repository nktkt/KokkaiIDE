//! High-speed parallel bulk PostgreSQL COPY ingester (`kokkaiide-ingest`).
//!
//! Ingests real Japanese government open datasets from `data/`:
//! - `data/rs/<year>/csv/*.csv` -> `rs_projects`, `rs_expenditures`, `rs_expenditure_links`, `rs_kpis`
//! - `data/mof/<year>/csv/*.csv` -> `mof_budgets`
//! - `data/kokkai/meetings.jsonl` -> `diet_meetings`, `diet_speeches` (with parallel static analysis!)
//! - `data/shuisho/questions.jsonl` -> `diet_questions`
//! Computes bidirectional `cross_references` and runs the 5-rule Fiscal & Governance Linter
//! into `diagnostics`, while preserving all durable `workspace_*` / `ai_*` / `user_preferences` tables!

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::time::Instant;

use chrono::Utc;
use kokkaiide_models::{AppError, AppResult, SpeechEntityHighlight};
use kokkaiide_parser::{
    analyze_speech, extract_snippet_around, format_yen_short, parse_mof_directory,
    parse_rs_directory, run_fiscal_linter, EntityDictionary, ExpenditureLinkInput,
    ExpenditureNodeInput, LintKpiInput, LintProjectInput, SpeechRefKind,
};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::Value;
use sqlx::postgres::PgPoolCopyExt;
use sqlx::PgPool;
use tracing::info;

use crate::analytics::invalidate_analytics_cache;
use crate::pool::set_meta;
use crate::text_utils::{
    push_copy_bool, push_copy_i32, push_copy_i64, push_copy_opt_f64, push_copy_opt_i32,
    push_copy_text,
};

const COPY_FLUSH_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct IngestReport {
    pub rs_projects: i64,
    pub rs_expenditures: i64,
    pub rs_expenditure_links: i64,
    pub rs_kpis: i64,
    pub mof_budgets: i64,
    pub diet_meetings: i64,
    pub diet_speeches: i64,
    pub diet_questions: i64,
    pub cross_references: i64,
    pub diagnostics: i64,
    pub elapsed_ms: u128,
}

#[derive(Debug, Deserialize)]
struct NdlMeetingLine {
    #[serde(rename = "issueID")]
    issue_id: String,
    session: i32,
    #[serde(rename = "nameOfHouse", default)]
    name_of_house: String,
    #[serde(rename = "nameOfMeeting", default)]
    name_of_meeting: String,
    #[serde(default)]
    issue: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    closing: Option<Value>,
    #[serde(rename = "meetingURL", default)]
    meeting_url: String,
    #[serde(rename = "pdfURL", default)]
    pdf_url: Option<String>,
    #[serde(rename = "speechRecord", default)]
    speech_record: Vec<NdlSpeechLine>,
}

#[derive(Debug, Deserialize)]
struct NdlSpeechLine {
    #[serde(rename = "speechID")]
    speech_id: String,
    #[serde(rename = "speechOrder", default)]
    speech_order: i32,
    #[serde(default)]
    speaker: String,
    #[serde(rename = "speakerYomi", default)]
    speaker_yomi: Option<String>,
    #[serde(rename = "speakerGroup", default)]
    speaker_group: Option<String>,
    #[serde(rename = "speakerPosition", default)]
    speaker_position: Option<String>,
    #[serde(rename = "speakerRole", default)]
    speaker_role: Option<String>,
    #[serde(default)]
    speech: String,
    #[serde(rename = "speechURL", default)]
    speech_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ShuishoLine {
    question_id: String,
    session_number: i32,
    #[serde(default)]
    house: String,
    #[serde(default)]
    question_number: i32,
    #[serde(default)]
    title: String,
    #[serde(default)]
    submitter: String,
    #[serde(default)]
    submitter_group: String,
    #[serde(default)]
    submitted_date: String,
    #[serde(default)]
    answered_date: String,
    #[serde(default)]
    question_text: String,
    #[serde(default)]
    answer_text: String,
    #[serde(default)]
    source_url: String,
    #[serde(default)]
    answer_url: String,
}

#[derive(Debug, Clone)]
struct ParsedSpeechRow {
    speech_id: String,
    issue_id: String,
    session_number: i32,
    house: String,
    meeting_name: String,
    meeting_date: String,
    speech_order: i32,
    speaker: String,
    speaker_yomi: String,
    speaker_group: String,
    speaker_position: String,
    speaker_role: String,
    speech_text: String,
    speech_url: String,
}

#[derive(Debug, Clone)]
struct CrossRefRow {
    source_type: &'static str,
    source_id: String,
    target_type: &'static str,
    target_id: String,
    fiscal_year: Option<i32>,
    ref_label: String,
    snippet: String,
    confidence: f64,
}

struct ProjectMetaPreview {
    fiscal_year: i32,
    ministry: String,
    project_name: String,
    total_budget: i64,
    execution_rate: Option<f64>,
}

struct RecipientMetaPreview {
    recipient_name: String,
    total_amount: i64,
}

async fn flush_copy(
    copy_in: &mut sqlx::postgres::PgCopyIn<sqlx::pool::PoolConnection<sqlx::Postgres>>,
    buf: &mut Vec<u8>,
) -> AppResult<()> {
    if buf.is_empty() {
        return Ok(());
    }
    copy_in
        .send(buf.as_slice())
        .await
        .map_err(|e| AppError::Internal(format!("COPY send failed: {e}")))?;
    buf.clear();
    Ok(())
}

/// Run full ingestion from `data_dir` (`rs/`, `mof/`, `kokkai/`, `shuisho/`) into PostgreSQL.
pub async fn ingest_all_from_data_dir(pool: &PgPool, data_dir: &Path) -> AppResult<IngestReport> {
    let started = Instant::now();
    let mut report = IngestReport::default();

    // 1. Parse RS CSVs (2024, 2025, 2026)
    let rs_dir = data_dir.join("rs");
    info!(dir = %rs_dir.display(), "Step 1/6: Parsing RS CSV datasets...");
    let rs_ds = parse_rs_directory(&rs_dir)
        .map_err(|e| AppError::Internal(format!("RS CSV parse failed: {e}")))?;
    info!(
        projects = rs_ds.projects.len(),
        expenditures = rs_ds.expenditures.len(),
        links = rs_ds.expenditure_links.len(),
        kpis = rs_ds.kpis.len(),
        "Parsed RS CSVs"
    );

    // 2. Parse MOF Budget CSVs
    let mof_dir = data_dir.join("mof");
    info!(dir = %mof_dir.display(), "Step 2/6: Parsing MOF Budget CSV datasets...");
    let mof_rows = parse_mof_directory(&mof_dir)
        .map_err(|e| AppError::Internal(format!("MOF CSV parse failed: {e}")))?;
    info!(mof_budgets = mof_rows.len(), "Parsed MOF CSVs");

    // 3. Parse NDL Diet Meetings & Speeches JSONL + Shugiin Questions JSONL
    let kokkai_path = data_dir.join("kokkai/meetings.jsonl");
    info!(path = %kokkai_path.display(), "Step 3/6: Parsing NDL Diet meetings & speeches...");
    let mut meetings: Vec<(String, i32, String, String, String, String, bool, i32, String, String)> =
        Vec::new();
    let mut speeches: Vec<ParsedSpeechRow> = Vec::new();
    if kokkai_path.is_file() {
        let f = File::open(&kokkai_path)
            .map_err(|e| AppError::Internal(format!("Failed to open {}: {e}", kokkai_path.display())))?;
        let reader = BufReader::new(f);
        let mut seen_issues: HashSet<String> = HashSet::new();
        let mut seen_speeches: HashSet<String> = HashSet::new();

        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(m) = serde_json::from_str::<NdlMeetingLine>(trimmed) else {
                continue;
            };
            if m.issue_id.is_empty() || !seen_issues.insert(m.issue_id.clone()) {
                continue;
            }
            let speech_count = m.speech_record.len() as i32;
            let is_closing = m.closing.as_ref().is_some_and(|v| {
                v.as_bool() == Some(true)
                    || v.as_str().is_some_and(|s| !s.trim().is_empty())
            });
            meetings.push((
                m.issue_id.clone(),
                m.session,
                m.name_of_house.clone(),
                m.name_of_meeting.clone(),
                m.issue.clone(),
                m.date.clone(),
                is_closing,
                speech_count,
                m.meeting_url.clone(),
                m.pdf_url.unwrap_or_default(),
            ));

            for sp in m.speech_record {
                if sp.speech_id.is_empty() || !seen_speeches.insert(sp.speech_id.clone()) {
                    continue;
                }
                speeches.push(ParsedSpeechRow {
                    speech_id: sp.speech_id,
                    issue_id: m.issue_id.clone(),
                    session_number: m.session,
                    house: m.name_of_house.clone(),
                    meeting_name: m.name_of_meeting.clone(),
                    meeting_date: m.date.clone(),
                    speech_order: sp.speech_order,
                    speaker: sp.speaker,
                    speaker_yomi: sp.speaker_yomi.unwrap_or_default(),
                    speaker_group: sp.speaker_group.unwrap_or_default(),
                    speaker_position: sp.speaker_position.unwrap_or_default(),
                    speaker_role: sp.speaker_role.unwrap_or_default(),
                    speech_text: sp.speech,
                    speech_url: sp.speech_url.unwrap_or_default(),
                });
            }
        }
    }
    info!(meetings = meetings.len(), speeches = speeches.len(), "Parsed NDL Kokkai JSONL");

    let shuisho_path = data_dir.join("shuisho/questions.jsonl");
    let mut questions: Vec<ShuishoLine> = Vec::new();
    if shuisho_path.is_file() {
        let f = File::open(&shuisho_path)
            .map_err(|e| AppError::Internal(format!("Failed to open {}: {e}", shuisho_path.display())))?;
        let reader = BufReader::new(f);
        let mut seen_q: HashSet<String> = HashSet::new();
        for line in reader.lines().map_while(Result::ok) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(q) = serde_json::from_str::<ShuishoLine>(trimmed) {
                if !q.question_id.is_empty() && seen_q.insert(q.question_id.clone()) {
                    questions.push(q);
                }
            }
        }
    }
    info!(questions = questions.len(), "Parsed Shugiin questions JSONL");

    // 4. Build EntityDictionary + Run Parallel Speech Analysis & Fiscal Linter!
    info!("Step 4/6: Building EntityDictionary, analyzing speeches in parallel & running Fiscal Linter...");
    let mut latest_proj_meta: HashMap<String, ProjectMetaPreview> = HashMap::new();
    for p in &rs_ds.projects {
        let replace = latest_proj_meta
            .get(&p.project_id)
            .is_none_or(|cur| p.fiscal_year > cur.fiscal_year);
        if replace {
            latest_proj_meta.insert(
                p.project_id.clone(),
                ProjectMetaPreview {
                    fiscal_year: p.fiscal_year,
                    ministry: p.ministry.clone(),
                    project_name: p.project_name.clone(),
                    total_budget: p.total_budget,
                    execution_rate: p.execution_rate,
                },
            );
        }
    }
    let dict_projects: Vec<(String, String)> = latest_proj_meta
        .iter()
        .map(|(pid, m)| (pid.clone(), m.project_name.clone()))
        .collect();

    // Aggregate top 3,000 corporate recipients for high-precision speech linking
    let mut recip_totals: HashMap<String, (String, i64)> = HashMap::new();
    for e in &rs_ds.expenditures {
        if e.corporate_number.len() == 13 && !e.recipient_name.is_empty() {
            let entry = recip_totals
                .entry(e.corporate_number.clone())
                .or_insert_with(|| (e.recipient_name.clone(), 0));
            entry.1 += e.amount.max(0);
        }
    }
    let mut recip_vec: Vec<(String, String, i64)> = recip_totals
        .into_iter()
        .map(|(cn, (name, amt))| (cn, name, amt))
        .collect();
    recip_vec.sort_by(|a, b| b.2.cmp(&a.2));
    recip_vec.truncate(3_000);

    let recip_meta: HashMap<String, RecipientMetaPreview> = recip_vec
        .iter()
        .map(|(cn, name, amt)| {
            (
                cn.clone(),
                RecipientMetaPreview {
                    recipient_name: name.clone(),
                    total_amount: *amt,
                },
            )
        })
        .collect();
    let dict_recipients: Vec<(String, String)> = recip_vec
        .into_iter()
        .map(|(cn, name, _)| (cn, name))
        .collect();

    let entity_dict = EntityDictionary::build(&dict_projects, &dict_recipients);

    // Analyze all speeches in parallel using Rayon!
    let speech_analysis: Vec<(String, Vec<CrossRefRow>)> = speeches
        .par_iter()
        .map(|sp| {
            let spans = analyze_speech(&sp.speech_text, Some(&entity_dict));
            let mut highlights: Vec<SpeechEntityHighlight> = Vec::with_capacity(spans.len().min(80));
            let mut refs: Vec<CrossRefRow> = Vec::new();
            let mut seen_ref_keys: HashSet<(&'static str, String)> = HashSet::new();

            for span in spans.into_iter().take(80) {
                match span.kind {
                    SpeechRefKind::Project => {
                        let pid = span.target_id.clone().unwrap_or_default();
                        let meta = latest_proj_meta.get(&pid);
                        let fy = meta.map(|m| m.fiscal_year);
                        let preview_title = meta
                            .map(|m| format!("{} ({})", m.project_name, m.ministry))
                            .unwrap_or_else(|| span.target_label.clone());
                        let preview_summary = meta
                            .map(|m| {
                                let rate_str = m
                                    .execution_rate
                                    .map(|r| format!(" / 執行率 {r:.1}%"))
                                    .unwrap_or_default();
                                format!(
                                    "FY{} 予算 {}{}",
                                    m.fiscal_year,
                                    format_yen_short(m.total_budget),
                                    rate_str
                                )
                            })
                            .unwrap_or_else(|| "行政事業レビュー事業".to_string());

                        highlights.push(SpeechEntityHighlight {
                            start_char: span.start_char,
                            end_char: span.end_char,
                            kind: "project".to_string(),
                            matched_text: span.text.clone(),
                            normalized_value: Some(pid.clone()),
                            target_type: Some("project".to_string()),
                            target_id: Some(pid.clone()),
                            fiscal_year: fy,
                            preview_title,
                            preview_summary,
                            confidence: span.confidence,
                        });

                        if !pid.is_empty() && seen_ref_keys.insert(("project", pid.clone())) {
                            refs.push(CrossRefRow {
                                source_type: "speech",
                                source_id: sp.speech_id.clone(),
                                target_type: "project",
                                target_id: pid,
                                fiscal_year: fy,
                                ref_label: span.target_label,
                                snippet: extract_snippet_around(
                                    &sp.speech_text,
                                    span.start_char,
                                    span.end_char,
                                    45,
                                ),
                                confidence: span.confidence,
                            });
                        }
                    }
                    SpeechRefKind::Recipient => {
                        let cn = span.target_id.clone().unwrap_or_default();
                        let meta = recip_meta.get(&cn);
                        let preview_title = meta
                            .map(|m| m.recipient_name.clone())
                            .unwrap_or_else(|| span.target_label.clone());
                        let preview_summary = meta
                            .map(|m| {
                                format!(
                                    "法人番号 {} / 累計支出 {}",
                                    cn,
                                    format_yen_short(m.total_amount)
                                )
                            })
                            .unwrap_or_else(|| format!("法人番号 {cn}"));

                        highlights.push(SpeechEntityHighlight {
                            start_char: span.start_char,
                            end_char: span.end_char,
                            kind: "recipient".to_string(),
                            matched_text: span.text.clone(),
                            normalized_value: Some(cn.clone()),
                            target_type: Some("recipient".to_string()),
                            target_id: Some(cn.clone()),
                            fiscal_year: None,
                            preview_title,
                            preview_summary,
                            confidence: span.confidence,
                        });

                        if !cn.is_empty() && seen_ref_keys.insert(("recipient", cn.clone())) {
                            refs.push(CrossRefRow {
                                source_type: "speech",
                                source_id: sp.speech_id.clone(),
                                target_type: "recipient",
                                target_id: cn,
                                fiscal_year: None,
                                ref_label: span.target_label,
                                snippet: extract_snippet_around(
                                    &sp.speech_text,
                                    span.start_char,
                                    span.end_char,
                                    45,
                                ),
                                confidence: span.confidence,
                            });
                        }
                    }
                    SpeechRefKind::Amount => {
                        let yen = span.normalized_yen.unwrap_or(0);
                        highlights.push(SpeechEntityHighlight {
                            start_char: span.start_char,
                            end_char: span.end_char,
                            kind: "amount".to_string(),
                            matched_text: span.text,
                            normalized_value: Some(yen.to_string()),
                            target_type: None,
                            target_id: None,
                            fiscal_year: None,
                            preview_title: format_yen_short(yen),
                            preview_summary: format!("{yen}円"),
                            confidence: span.confidence,
                        });
                    }
                    SpeechRefKind::Statute => {
                        highlights.push(SpeechEntityHighlight {
                            start_char: span.start_char,
                            end_char: span.end_char,
                            kind: "statute".to_string(),
                            matched_text: span.text.clone(),
                            normalized_value: span.target_id.clone(),
                            target_type: Some("statute".to_string()),
                            target_id: span.target_id,
                            fiscal_year: None,
                            preview_title: span.text,
                            preview_summary: "法令条文参照".to_string(),
                            confidence: span.confidence,
                        });
                    }
                    SpeechRefKind::PastAnswer => {
                        highlights.push(SpeechEntityHighlight {
                            start_char: span.start_char,
                            end_char: span.end_char,
                            kind: "past_answer".to_string(),
                            matched_text: span.text.clone(),
                            normalized_value: None,
                            target_type: Some("past_answer".to_string()),
                            target_id: None,
                            fiscal_year: None,
                            preview_title: span.text,
                            preview_summary: "過去答弁・政府見解の引用".to_string(),
                            confidence: span.confidence,
                        });
                    }
                }
            }

            let json_str = serde_json::to_string(&highlights).unwrap_or_else(|_| "[]".to_string());
            (json_str, refs)
        })
        .collect();

    // Collect cross-references from speeches & questions
    let mut all_cross_refs: Vec<CrossRefRow> = Vec::new();
    let mut speech_refs_json: Vec<String> = Vec::with_capacity(speech_analysis.len());
    for (jstr, mut refs) in speech_analysis {
        speech_refs_json.push(jstr);
        all_cross_refs.append(&mut refs);
    }

    for q in &questions {
        let combined = format!("{}\n{}\n{}", q.title, q.question_text, q.answer_text);
        let spans = analyze_speech(&combined, Some(&entity_dict));
        let mut seen: HashSet<(&'static str, String)> = HashSet::new();
        for sp in spans {
            match sp.kind {
                SpeechRefKind::Project => {
                    if let Some(pid) = sp.target_id {
                        if seen.insert(("project", pid.clone())) {
                            let fy = latest_proj_meta.get(&pid).map(|m| m.fiscal_year);
                            all_cross_refs.push(CrossRefRow {
                                source_type: "question",
                                source_id: q.question_id.clone(),
                                target_type: "project",
                                target_id: pid,
                                fiscal_year: fy,
                                ref_label: sp.target_label,
                                snippet: extract_snippet_around(&combined, sp.start_char, sp.end_char, 45),
                                confidence: sp.confidence,
                            });
                        }
                    }
                }
                SpeechRefKind::Recipient => {
                    if let Some(cn) = sp.target_id {
                        if seen.insert(("recipient", cn.clone())) {
                            all_cross_refs.push(CrossRefRow {
                                source_type: "question",
                                source_id: q.question_id.clone(),
                                target_type: "recipient",
                                target_id: cn,
                                fiscal_year: None,
                                ref_label: sp.target_label,
                                snippet: extract_snippet_around(&combined, sp.start_char, sp.end_char, 45),
                                confidence: sp.confidence,
                            });
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // Run 5-rule Fiscal & Governance Linter
    let lint_projects: Vec<LintProjectInput> = rs_ds
        .projects
        .iter()
        .map(|p| LintProjectInput {
            fiscal_year: p.fiscal_year,
            project_id: p.project_id.clone(),
            ministry: p.ministry.clone(),
            project_name: p.project_name.clone(),
            total_budget: p.total_budget,
            carryover: p.carryover,
            execution_amount: p.execution_amount,
            execution_rate: p.execution_rate,
            next_year_request: p.next_year_request,
        })
        .collect();

    let mut lint_exps: HashMap<(i32, String), Vec<ExpenditureNodeInput>> = HashMap::new();
    for e in &rs_ds.expenditures {
        lint_exps
            .entry((e.fiscal_year, e.project_id.clone()))
            .or_default()
            .push(ExpenditureNodeInput {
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
            });
    }

    let mut lint_links: HashMap<(i32, String), Vec<ExpenditureLinkInput>> = HashMap::new();
    for l in &rs_ds.expenditure_links {
        lint_links
            .entry((l.fiscal_year, l.project_id.clone()))
            .or_default()
            .push(ExpenditureLinkInput {
                from_block_id: l.from_block_id.clone(),
                from_block_name: l.from_block_name.clone(),
                to_block_id: l.to_block_id.clone(),
                to_block_name: l.to_block_name.clone(),
                amount: l.amount,
                flow_type: l.flow_type.clone(),
            });
    }

    let mut lint_kpis: HashMap<(i32, String), Vec<LintKpiInput>> = HashMap::new();
    for k in &rs_ds.kpis {
        lint_kpis
            .entry((k.fiscal_year, k.project_id.clone()))
            .or_default()
            .push(LintKpiInput {
                fiscal_year: k.fiscal_year,
                project_id: k.project_id.clone(),
                kpi_type: k.kpi_type.clone(),
                indicator_name: k.indicator_name.clone(),
                achievement_rate: k.achievement_rate,
            });
    }

    let diagnostics = run_fiscal_linter(&lint_projects, &lint_exps, &lint_links, &lint_kpis);
    info!(
        cross_refs = all_cross_refs.len(),
        diagnostics = diagnostics.len(),
        "Computed cross-references and Fiscal Linter diagnostics"
    );

    // 5. Truncate corpus tables (NEVER touch workspace_*, ai_*, activity_history, user_preferences!)
    info!("Step 5/6: Bulk loading into PostgreSQL via COPY FROM STDIN...");
    sqlx::query(
        r#"
        TRUNCATE TABLE
            rs_projects,
            rs_expenditures,
            rs_expenditure_links,
            rs_kpis,
            mof_budgets,
            diet_meetings,
            diet_speeches,
            diet_questions,
            cross_references,
            diagnostics
        RESTART IDENTITY
        "#,
    )
    .execute(pool)
    .await
    .map_err(|e| AppError::Internal(format!("TRUNCATE corpus tables failed: {e}")))?;

    // COPY rs_projects
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY rs_projects (fiscal_year, project_id, ministry, bureau, division, project_name, start_year, end_year, summary, purpose, current_issue, budget_year, initial_budget, supplementary_budget, carryover, reserve_fund, total_budget, execution_amount, execution_rate, next_year_request, is_fund, account_category, implementation_method, related_laws_json, policy_tags_json, raw_json) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_projects start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for p in &rs_ds.projects {
            push_copy_i32(&mut buf, p.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.project_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.ministry);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.bureau);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.division);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.project_name);
            buf.push(b'\t');
            push_copy_opt_i32(&mut buf, p.start_year);
            buf.push(b'\t');
            push_copy_opt_i32(&mut buf, p.end_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.summary);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.purpose);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.current_issue);
            buf.push(b'\t');
            push_copy_opt_i32(&mut buf, p.budget_year);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.initial_budget);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.supplementary_budget);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.carryover);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.reserve_fund);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.total_budget);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.execution_amount);
            buf.push(b'\t');
            push_copy_opt_f64(&mut buf, p.execution_rate);
            buf.push(b'\t');
            push_copy_i64(&mut buf, p.next_year_request);
            buf.push(b'\t');
            push_copy_bool(&mut buf, p.is_fund);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.account_category);
            buf.push(b'\t');
            push_copy_text(&mut buf, &p.implementation_method);
            buf.push(b'\t');
            push_copy_text(&mut buf, &json_str_safe(&p.related_laws_json));
            buf.push(b'\t');
            push_copy_text(&mut buf, &json_str_safe(&p.policy_tags_json));
            buf.push(b'\t');
            push_copy_text(&mut buf, &json_str_safe(&p.raw_json));
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.rs_projects = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_projects finish failed: {e}")))?
            as i64;
    }

    // COPY rs_expenditures
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY rs_expenditures (fiscal_year, project_id, block_id, block_name, recipient_name, corporate_number, location, amount, block_total_amount, contract_method, bidder_count, is_single_bid, expense_category, purpose, is_other_recipient) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_expenditures start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for e in &rs_ds.expenditures {
            push_copy_i32(&mut buf, e.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.project_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.block_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.block_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.recipient_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.corporate_number);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.location);
            buf.push(b'\t');
            push_copy_i64(&mut buf, e.amount);
            buf.push(b'\t');
            push_copy_i64(&mut buf, e.block_total_amount);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.contract_method);
            buf.push(b'\t');
            push_copy_opt_i32(&mut buf, e.bidder_count);
            buf.push(b'\t');
            push_copy_bool(&mut buf, e.is_single_bid);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.expense_category);
            buf.push(b'\t');
            push_copy_text(&mut buf, &e.purpose);
            buf.push(b'\t');
            push_copy_bool(&mut buf, e.is_other_recipient);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.rs_expenditures = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_expenditures finish failed: {e}")))?
            as i64;
    }

    // COPY rs_expenditure_links
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY rs_expenditure_links (fiscal_year, project_id, from_block_id, from_block_name, to_block_id, to_block_name, amount, flow_type) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_expenditure_links start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for l in &rs_ds.expenditure_links {
            push_copy_i32(&mut buf, l.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &l.project_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &l.from_block_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &l.from_block_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &l.to_block_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &l.to_block_name);
            buf.push(b'\t');
            push_copy_i64(&mut buf, l.amount);
            buf.push(b'\t');
            push_copy_text(&mut buf, &l.flow_type);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.rs_expenditure_links = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_expenditure_links finish failed: {e}")))?
            as i64;
    }

    // COPY rs_kpis
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY rs_kpis (fiscal_year, project_id, kpi_type, indicator_name, unit, target_year, target_value, actual_value, achievement_rate, note) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_kpis start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for k in &rs_ds.kpis {
            push_copy_i32(&mut buf, k.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.project_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.kpi_type);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.indicator_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.unit);
            buf.push(b'\t');
            push_copy_opt_i32(&mut buf, k.target_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.target_value);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.actual_value);
            buf.push(b'\t');
            push_copy_opt_f64(&mut buf, k.achievement_rate);
            buf.push(b'\t');
            push_copy_text(&mut buf, &k.note);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.rs_kpis = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY rs_kpis finish failed: {e}")))?
            as i64;
    }

    // COPY mof_budgets
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY mof_budgets (fiscal_year, budget_type, account_type, account_name, ministry, organization, item_code, item_name, subitem_name, amount, prev_amount, note) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY mof_budgets start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for m in &mof_rows {
            push_copy_i32(&mut buf, m.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.budget_type);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.account_type);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.account_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.ministry);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.organization);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.item_code);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.item_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.subitem_name);
            buf.push(b'\t');
            push_copy_i64(&mut buf, m.amount);
            buf.push(b'\t');
            push_copy_i64(&mut buf, m.prev_amount);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.note);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.mof_budgets = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY mof_budgets finish failed: {e}")))?
            as i64;
    }

    // COPY diet_meetings
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY diet_meetings (issue_id, session_number, house, meeting_name, issue_number, meeting_date, closing, speech_count, meeting_url, pdf_url) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY diet_meetings start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for m in &meetings {
            push_copy_text(&mut buf, &m.0);
            buf.push(b'\t');
            push_copy_i32(&mut buf, m.1);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.2);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.3);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.4);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.5);
            buf.push(b'\t');
            push_copy_bool(&mut buf, m.6);
            buf.push(b'\t');
            push_copy_i32(&mut buf, m.7);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.8);
            buf.push(b'\t');
            push_copy_text(&mut buf, &m.9);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.diet_meetings = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY diet_meetings finish failed: {e}")))?
            as i64;
    }

    // COPY diet_speeches
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY diet_speeches (speech_id, issue_id, session_number, house, meeting_name, meeting_date, speech_order, speaker, speaker_yomi, speaker_group, speaker_position, speaker_role, speech_text, speech_url, extracted_refs_json) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY diet_speeches start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for (sp, refs_json) in speeches.iter().zip(speech_refs_json.iter()) {
            push_copy_text(&mut buf, &sp.speech_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.issue_id);
            buf.push(b'\t');
            push_copy_i32(&mut buf, sp.session_number);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.house);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.meeting_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.meeting_date);
            buf.push(b'\t');
            push_copy_i32(&mut buf, sp.speech_order);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speaker);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speaker_yomi);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speaker_group);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speaker_position);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speaker_role);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speech_text);
            buf.push(b'\t');
            push_copy_text(&mut buf, &sp.speech_url);
            buf.push(b'\t');
            push_copy_text(&mut buf, refs_json);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.diet_speeches = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY diet_speeches finish failed: {e}")))?
            as i64;
    }

    // COPY diet_questions
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY diet_questions (question_id, session_number, house, question_number, title, submitter, submitter_group, submitted_date, answered_date, question_text, answer_text, source_url, answer_url) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY diet_questions start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for q in &questions {
            push_copy_text(&mut buf, &q.question_id);
            buf.push(b'\t');
            push_copy_i32(&mut buf, q.session_number);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.house);
            buf.push(b'\t');
            push_copy_i32(&mut buf, q.question_number);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.title);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.submitter);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.submitter_group);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.submitted_date);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.answered_date);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.question_text);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.answer_text);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.source_url);
            buf.push(b'\t');
            push_copy_text(&mut buf, &q.answer_url);
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.diet_questions = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY diet_questions finish failed: {e}")))?
            as i64;
    }

    // COPY cross_references
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY cross_references (source_type, source_id, target_type, target_id, fiscal_year, ref_label, snippet, confidence) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY cross_references start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        for cr in &all_cross_refs {
            push_copy_text(&mut buf, cr.source_type);
            buf.push(b'\t');
            push_copy_text(&mut buf, &cr.source_id);
            buf.push(b'\t');
            push_copy_text(&mut buf, cr.target_type);
            buf.push(b'\t');
            push_copy_text(&mut buf, &cr.target_id);
            buf.push(b'\t');
            push_copy_opt_i32(&mut buf, cr.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &cr.ref_label);
            buf.push(b'\t');
            push_copy_text(&mut buf, &cr.snippet);
            buf.push(b'\t');
            push_copy_opt_f64(&mut buf, Some(cr.confidence));
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.cross_references = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY cross_references finish failed: {e}")))?
            as i64;
    }

    // COPY diagnostics (deduplicated by deterministic ID)
    {
        let mut copy_in = pool
            .copy_in_raw(
                "COPY diagnostics (id, rule_code, rule_label, severity, target_type, target_id, fiscal_year, ministry, project_name, title, detail, metrics_json) FROM STDIN",
            )
            .await
            .map_err(|e| AppError::Internal(format!("COPY diagnostics start failed: {e}")))?;
        let mut buf = Vec::with_capacity(COPY_FLUSH_BYTES);
        let mut seen_ids: HashSet<String> = HashSet::new();
        for d in &diagnostics {
            if !seen_ids.insert(d.id.clone()) {
                continue;
            }
            push_copy_text(&mut buf, &d.id);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.rule_code);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.rule_label);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.severity);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.target_type);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.target_id);
            buf.push(b'\t');
            push_copy_i32(&mut buf, d.fiscal_year);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.ministry);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.project_name);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.title);
            buf.push(b'\t');
            push_copy_text(&mut buf, &d.detail);
            buf.push(b'\t');
            push_copy_text(&mut buf, &json_str_safe(&d.metrics_json));
            buf.push(b'\n');
            if buf.len() >= COPY_FLUSH_BYTES {
                flush_copy(&mut copy_in, &mut buf).await?;
            }
        }
        flush_copy(&mut copy_in, &mut buf).await?;
        report.diagnostics = copy_in
            .finish()
            .await
            .map_err(|e| AppError::Internal(format!("COPY diagnostics finish failed: {e}")))?
            as i64;
    }

    // 6. ANALYZE & write index_meta watermarks
    info!("Step 6/6: Updating PostgreSQL stats & index_meta watermarks...");
    let _ = sqlx::query("ANALYZE").execute(pool).await;

    let now_str = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    set_meta(pool, "last_ingest_at", &now_str).await?;
    set_meta(pool, "rs_projects_count", &report.rs_projects.to_string()).await?;
    set_meta(pool, "diet_speeches_count", &report.diet_speeches.to_string()).await?;
    set_meta(pool, "diagnostics_count", &report.diagnostics.to_string()).await?;

    invalidate_analytics_cache();
    report.elapsed_ms = started.elapsed().as_millis();
    Ok(report)
}

fn json_str_safe(v: &Value) -> String {
    serde_json::to_string(v).unwrap_or_else(|_| "{}".to_string())
}
