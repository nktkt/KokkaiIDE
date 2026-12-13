//! 答弁書・政策ドラフト整合性チェッカー (`POST /api/ai/check-draft`).
//!
//! Analyzes a draft Diet answer or policy memo against real ingested RS projects,
//! expenditure procurement records, Fiscal Linter diagnostics, and past Diet speeches.

use std::collections::HashSet;
use std::time::Instant;

use kokkaiide_db::{
    get_project_detail, list_diagnostics, unified_search, DiagnosticsQuery, PgPool, SearchParams,
};
use kokkaiide_models::{
    AiCitation, AppError, AppResult, DiagnosticItem, DraftCheckFinding, DraftCheckRequest,
    DraftCheckResponse, ExtractedAmountItem,
};
use kokkaiide_parser::{analyze_speech, format_yen_short, SpeechRefKind};

use crate::assistant::extract_search_keywords;

pub async fn check_draft(
    pool: &PgPool,
    req: &DraftCheckRequest,
) -> AppResult<DraftCheckResponse> {
    let started = Instant::now();
    let draft = req.draft_text.trim();
    if draft.is_empty() {
        return Err(AppError::BadRequest("draft_text must not be empty".into()));
    }

    // 1. Statically extract monetary amounts & statute citations from the draft
    let spans = analyze_speech(draft, None);
    let mut extracted_amounts: Vec<ExtractedAmountItem> = Vec::new();
    let mut extracted_laws: Vec<String> = Vec::new();
    let mut seen_laws: HashSet<String> = HashSet::new();

    for sp in &spans {
        match sp.kind {
            SpeechRefKind::Amount => {
                if let Some(yen) = sp.normalized_yen {
                    extracted_amounts.push(ExtractedAmountItem {
                        text: sp.text.clone(),
                        yen,
                    });
                }
            }
            SpeechRefKind::Statute => {
                if seen_laws.insert(sp.text.clone()) {
                    extracted_laws.push(sp.text.clone());
                }
            }
            _ => {}
        }
    }

    // 2. Retrieve related RS projects & Diet speeches via PGroonga
    let keywords = extract_search_keywords(draft);
    let search_q = if !keywords.is_empty() {
        keywords
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>()
            .join(" OR ")
    } else {
        draft.chars().take(40).collect()
    };

    let mut ministry_hint: Option<String> = None;
    for m in [
        "デジタル庁",
        "内閣官房",
        "内閣府",
        "総務省",
        "法務省",
        "外務省",
        "財務省",
        "文部科学省",
        "厚生労働省",
        "農林水産省",
        "経済産業省",
        "国土交通省",
        "環境省",
        "防衛省",
        "こども家庭庁",
    ] {
        if draft.contains(m) {
            ministry_hint = Some(m.to_string());
            break;
        }
    }

    let sr = unified_search(
        pool,
        &SearchParams {
            q: search_q,
            scope: "all".into(),
            fiscal_year: req.fiscal_year,
            ministry: ministry_hint,
            house: None,
            limit: Some(6),
            offset: 0,
        },
    )
    .await?;

    let related_projects = sr.results.projects;
    let related_speeches = sr.results.speeches;

    // 3. Collect diagnostics attached to the top related RS projects
    let mut related_diagnostics: Vec<DiagnosticItem> = Vec::new();
    let mut seen_diag: HashSet<String> = HashSet::new();
    let mut findings: Vec<DraftCheckFinding> = Vec::new();

    let claims_all_competitive = draft.contains("すべて一般競争")
        || draft.contains("全て一般競争")
        || draft.contains("すべてが一般競争")
        || draft.contains("随意契約はない")
        || draft.contains("再委託はない");

    let claims_high_execution = draft.contains("着実に執行")
        || draft.contains("適切に執行")
        || draft.contains("全額執行")
        || draft.contains("高い執行率");

    for proj in related_projects.iter().take(4) {
        // Check diagnostics on this project
        if let Ok(dr) = list_diagnostics(
            pool,
            &DiagnosticsQuery {
                target_type: Some("project".into()),
                target_id: Some(proj.project_id.clone()),
                fiscal_year: Some(proj.fiscal_year),
                limit: 10,
                ..Default::default()
            },
        )
        .await
        {
            for d in dr.items {
                if seen_diag.insert(d.id.clone()) {
                    findings.push(DraftCheckFinding {
                        severity: d.severity.clone(),
                        category: format!("linter_{}", d.rule_code.to_ascii_lowercase()),
                        title: format!("[{}] {}", d.rule_label, d.title),
                        detail: d.detail.clone(),
                        citation: Some(AiCitation {
                            kind: "project".into(),
                            id: proj.project_id.clone(),
                            fiscal_year: Some(proj.fiscal_year),
                            title: proj.project_name.clone(),
                            subtitle: format!("{} / FY{}", proj.ministry, proj.fiscal_year),
                            snippet: d.title.clone(),
                        }),
                    });
                    related_diagnostics.push(d);
                }
            }
        }

        // Check budget amount discrepancy against draft extracted amounts
        if proj.total_budget > 0 && !extracted_amounts.is_empty() {
            // Find closest mentioned amount within 0.2x..5x order of magnitude
            if let Some(closest) = extracted_amounts
                .iter()
                .filter(|a| {
                    let ratio = (a.yen as f64) / (proj.total_budget as f64);
                    (0.2..=5.0).contains(&ratio)
                })
                .min_by_key(|a| (a.yen - proj.total_budget).abs())
            {
                let diff = (closest.yen - proj.total_budget).abs();
                let diff_ratio = (diff as f64) / (proj.total_budget as f64);
                if diff_ratio >= 0.08 {
                    findings.push(DraftCheckFinding {
                        severity: if diff_ratio >= 0.25 {
                            "error".into()
                        } else {
                            "warning".into()
                        },
                        category: "budget_mismatch".into(),
                        title: format!(
                            "記載金額 ({}) と RS 登録予算 ({}) に乖離があります",
                            closest.text,
                            format_yen_short(proj.total_budget)
                        ),
                        detail: format!(
                            "ドラフト記載: {} / FY{}「{}」({}): 歳出予算現額 {}、執行額 {}。当初予算と補正・繰越を含めた歳出予算現額の違いがないか確認してください。",
                            format_yen_short(closest.yen),
                            proj.fiscal_year,
                            proj.project_name,
                            proj.ministry,
                            format_yen_short(proj.total_budget),
                            format_yen_short(proj.execution_amount),
                        ),
                        citation: Some(AiCitation {
                            kind: "project".into(),
                            id: proj.project_id.clone(),
                            fiscal_year: Some(proj.fiscal_year),
                            title: proj.project_name.clone(),
                            subtitle: proj.ministry.clone(),
                            snippet: format!(
                                "FY{} 予算現額 {} / 執行額 {}",
                                proj.fiscal_year,
                                format_yen_short(proj.total_budget),
                                format_yen_short(proj.execution_amount)
                            ),
                        }),
                    });
                }
            }
        }

        // Check procurement / execution claims against actual project detail
        if claims_all_competitive || claims_high_execution {
            if let Ok(detail) = get_project_detail(pool, &proj.project_id, Some(proj.fiscal_year)).await {
                if claims_all_competitive {
                    if let Some(sb_ratio) = detail.expenditure_summary.single_bid_ratio {
                        if sb_ratio >= 0.20 {
                            findings.push(DraftCheckFinding {
                                severity: "error".into(),
                                category: "procurement_contradiction".into(),
                                title: format!(
                                    "「一般競争入札のみ」趣旨の記述と随意契約・一者応札実績 ({:.1}%) が矛盾する恐れ",
                                    sb_ratio * 100.0
                                ),
                                detail: format!(
                                    "FY{}「{}」では支出額計 {} のうち {}（{:.1}%、{}件）が随意契約または一者応札となっています。",
                                    proj.fiscal_year,
                                    proj.project_name,
                                    format_yen_short(detail.expenditure_summary.total_amount),
                                    format_yen_short(detail.expenditure_summary.single_bid_amount),
                                    sb_ratio * 100.0,
                                    detail.expenditure_summary.single_bid_count,
                                ),
                                citation: Some(AiCitation {
                                    kind: "project".into(),
                                    id: proj.project_id.clone(),
                                    fiscal_year: Some(proj.fiscal_year),
                                    title: proj.project_name.clone(),
                                    subtitle: proj.ministry.clone(),
                                    snippet: format!("随契・一者応札比率 {:.1}%", sb_ratio * 100.0),
                                }),
                            });
                        }
                    }
                }
                if claims_high_execution {
                    if let Some(rate) = detail.project.execution_rate {
                        if rate < 70.0 {
                            findings.push(DraftCheckFinding {
                                severity: "warning".into(),
                                category: "execution_contradiction".into(),
                                title: format!(
                                    "「着実・適切な執行」記述に対し実際の執行率が {:.1}% に留まっています",
                                    rate
                                ),
                                detail: format!(
                                    "FY{}「{}」の歳出予算現額 {} に対し執行額は {}（執行率 {:.1}%）です。",
                                    proj.fiscal_year,
                                    proj.project_name,
                                    format_yen_short(detail.project.total_budget),
                                    format_yen_short(detail.project.execution_amount),
                                    rate
                                ),
                                citation: Some(AiCitation {
                                    kind: "project".into(),
                                    id: proj.project_id.clone(),
                                    fiscal_year: Some(proj.fiscal_year),
                                    title: proj.project_name.clone(),
                                    subtitle: proj.ministry.clone(),
                                    snippet: format!("執行率 {:.1}%", rate),
                                }),
                            });
                        }
                    }
                }
            }
        }
    }

    // 4. Add contextual reference finding for past Diet speeches
    if let Some(top_speech) = related_speeches.first() {
        findings.push(DraftCheckFinding {
            severity: "info".into(),
            category: "past_statement_context".into(),
            title: format!(
                "関連する国会答弁・審議（{}・{} {}）との整合性を確認してください",
                top_speech.meeting_date, top_speech.house, top_speech.meeting_name
            ),
            detail: format!(
                "発言者: {}（{}）— {}",
                top_speech.speaker,
                top_speech.speaker_position,
                top_speech
                    .snippet_html
                    .replace("<mark>", "")
                    .replace("</mark>", "")
            ),
            citation: Some(AiCitation {
                kind: "speech".into(),
                id: top_speech.speech_id.clone(),
                fiscal_year: None,
                title: format!("{} ({} {})", top_speech.speaker, top_speech.house, top_speech.meeting_name),
                subtitle: format!("{} / 第{}回国会", top_speech.meeting_date, top_speech.session_number),
                snippet: top_speech
                    .snippet_html
                    .replace("<mark>", "")
                    .replace("</mark>", ""),
            }),
        });
    }

    // Sort findings by severity
    findings.sort_by_key(|f| match f.severity.as_str() {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    });

    let has_error = findings.iter().any(|f| f.severity == "error");
    let warn_count = findings.iter().filter(|f| f.severity == "warning").count();
    let risk_level = if has_error || warn_count >= 3 {
        "high"
    } else if warn_count >= 1 {
        "medium"
    } else {
        "low"
    }
    .to_string();

    let summary = format!(
        "入力ドラフト「{}」に対し、関連する行政事業 {} 件、国会発言 {} 件、健全性診断 {} 件を照合し、{} 件の要確認事項を検出しました。",
        req.title.trim(),
        related_projects.len(),
        related_speeches.len(),
        related_diagnostics.len(),
        findings.len(),
    );

    Ok(DraftCheckResponse {
        summary,
        risk_level,
        extracted_amounts,
        extracted_laws,
        findings,
        related_projects,
        related_speeches,
        related_diagnostics,
        latency_ms: started.elapsed().as_millis() as u64,
    })
}
