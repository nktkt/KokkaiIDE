//! Diet Speeches, Meetings, and Written Questions/Answers (質問主意書・答弁書) queries.

use kokkaiide_models::{
    AppError, AppResult, CrossRefItem, MeetingDetailResponse, MeetingFacet, MeetingListResponse,
    MeetingRelatedProject, MeetingSpeechItem, MeetingSummary, QuestionDetail,
    QuestionDetailResponse, QuestionListItem, QuestionListResponse, RelatedSpeechRef,
    SpeakerGroupFacet, SpeechDetail, SpeechDetailResponse, SpeechEntityHighlight, SpeechFacets,
    SpeechListItem, SpeechListResponse,
};
use kokkaiide_parser::{analyze_speech, format_yen_short, ExtractedSpeechSpan};
use serde_json::Value;
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

use crate::text_utils::{
    escape_ilike, make_fallback_snippet, prepare_pgroonga_query, split_query_tokens,
    transform_pgroonga_snippets,
};

#[derive(Debug, Clone, Default)]
pub struct SpeechListQuery {
    pub session: Option<i32>,
    pub house: Option<String>,
    pub meeting_name: Option<String>,
    pub speaker: Option<String>,
    pub speaker_group: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub q: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list_speeches(pool: &PgPool, q: &SpeechListQuery) -> AppResult<SpeechListResponse> {
    let limit = q.limit.clamp(1, 100);
    let offset = q.offset.max(0);
    let pgr_q = q
        .q
        .as_deref()
        .map(prepare_pgroonga_query)
        .filter(|s| !s.is_empty());

    match list_speeches_inner(pool, q, pgr_q.as_deref(), limit, offset, true).await {
        Ok(res) => Ok(res),
        Err(_) if pgr_q.is_some() => {
            list_speeches_inner(pool, q, pgr_q.as_deref(), limit, offset, false).await
        }
        Err(e) => Err(e),
    }
}

async fn list_speeches_inner(
    pool: &PgPool,
    q: &SpeechListQuery,
    pgr_q: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<SpeechListResponse> {
    let op = if use_query_syntax { "&@~" } else { "&@" };
    let tokens = pgr_q.map(split_query_tokens).unwrap_or_default();

    let apply_where = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE 1=1");
        if let Some(sess) = q.session {
            qb.push(" AND s.session_number = ").push_bind(sess);
        }
        if let Some(h) = q.house.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND s.house = ").push_bind(h.to_string());
        }
        if let Some(m) = q
            .meeting_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            qb.push(" AND s.meeting_name = ").push_bind(m.to_string());
        }
        if let Some(sp) = q.speaker.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let pat = format!("%{}%", escape_ilike(sp));
            qb.push(" AND s.speaker ILIKE ")
                .push_bind(pat)
                .push(" ESCAPE '\\'");
        }
        if let Some(sg) = q
            .speaker_group
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            qb.push(" AND s.speaker_group = ").push_bind(sg.to_string());
        }
        if let Some(df) = q.date_from.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND s.meeting_date >= ").push_bind(df.to_string());
        }
        if let Some(dt) = q.date_to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND s.meeting_date <= ").push_bind(dt.to_string());
        }
        if let Some(kw) = pgr_q {
            qb.push(" AND (s.speech_text ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR s.speaker ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR s.meeting_name ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(")");
        }
    };

    let mut cqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT COUNT(*)::bigint FROM diet_speeches s");
    apply_where(&mut cqb);
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Speech count failed: {e}")))?;

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            s.speech_id, s.issue_id, s.session_number, s.house, s.meeting_name, s.meeting_date,
            s.speech_order, s.speaker, s.speaker_group, s.speaker_position, s.speaker_role,
            s.speech_url, LEFT(s.speech_text, 400) AS speech_head,
            jsonb_array_length(s.extracted_refs_json)::bigint AS ref_count
        "#,
    );
    if let Some(kw) = pgr_q {
        qb.push(", pgroonga_snippet_html(s.speech_text, pgroonga_query_extract_keywords(")
            .push_bind(kw.to_string())
            .push(")) AS snips");
    }
    qb.push(" FROM diet_speeches s");
    apply_where(&mut qb);

    if pgr_q.is_some() {
        qb.push(" ORDER BY pgroonga_score(s.tableoid, s.ctid) DESC, s.meeting_date DESC, s.speech_order ASC");
    } else {
        qb.push(" ORDER BY s.meeting_date DESC, s.issue_id DESC, s.speech_order ASC");
    }
    qb.push(" LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Speech list failed: {e}")))?;

    let items: Vec<SpeechListItem> = rows
        .into_iter()
        .map(|r| {
            let head: String = r.try_get("speech_head").unwrap_or_default();
            let snips: Vec<String> = r.try_get("snips").unwrap_or_default();
            let snippet_html = if pgr_q.is_some() {
                transform_pgroonga_snippets(&snips)
                    .unwrap_or_else(|| make_fallback_snippet(&head, &tokens, 70))
            } else {
                make_fallback_snippet(&head, &[], 90)
            };

            SpeechListItem {
                speech_id: r.try_get("speech_id").unwrap_or_default(),
                issue_id: r.try_get("issue_id").unwrap_or_default(),
                session_number: r.try_get("session_number").unwrap_or(0),
                house: r.try_get("house").unwrap_or_default(),
                meeting_name: r.try_get("meeting_name").unwrap_or_default(),
                meeting_date: r.try_get("meeting_date").unwrap_or_default(),
                speech_order: r.try_get("speech_order").unwrap_or(0),
                speaker: r.try_get("speaker").unwrap_or_default(),
                speaker_group: r.try_get("speaker_group").unwrap_or_default(),
                speaker_position: r.try_get("speaker_position").unwrap_or_default(),
                speaker_role: r.try_get("speaker_role").unwrap_or_default(),
                snippet_html,
                speech_url: r.try_get("speech_url").unwrap_or_default(),
                ref_count: r.try_get("ref_count").unwrap_or(0),
            }
        })
        .collect();

    // Load global facets concurrently
    let sessions_fut = sqlx::query_scalar::<_, i32>(
        "SELECT DISTINCT session_number FROM diet_meetings ORDER BY session_number DESC",
    )
    .fetch_all(pool);
    let houses_fut = sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT house FROM diet_meetings WHERE house <> '' ORDER BY house ASC",
    )
    .fetch_all(pool);
    let meetings_fut = sqlx::query(
        r#"
        SELECT meeting_name, COUNT(*)::bigint AS cnt
        FROM diet_speeches
        WHERE meeting_name <> ''
        GROUP BY meeting_name
        ORDER BY cnt DESC
        LIMIT 25
        "#,
    )
    .fetch_all(pool);
    let groups_fut = sqlx::query(
        r#"
        SELECT speaker_group, COUNT(*)::bigint AS cnt
        FROM diet_speeches
        WHERE speaker_group <> ''
        GROUP BY speaker_group
        ORDER BY cnt DESC
        LIMIT 20
        "#,
    )
    .fetch_all(pool);

    let (sessions, houses, meeting_rows, group_rows) =
        tokio::try_join!(sessions_fut, houses_fut, meetings_fut, groups_fut)
            .map_err(|e| AppError::Internal(format!("Speech facets query failed: {e}")))?;

    let facets = SpeechFacets {
        sessions,
        houses,
        meetings: meeting_rows
            .into_iter()
            .map(|r| MeetingFacet {
                meeting_name: r.try_get("meeting_name").unwrap_or_default(),
                count: r.try_get("cnt").unwrap_or(0),
            })
            .collect(),
        speaker_groups: group_rows
            .into_iter()
            .map(|r| SpeakerGroupFacet {
                speaker_group: r.try_get("speaker_group").unwrap_or_default(),
                count: r.try_get("cnt").unwrap_or(0),
            })
            .collect(),
    };

    Ok(SpeechListResponse {
        total,
        facets,
        items,
    })
}

fn spans_to_entity_highlights(spans: Vec<ExtractedSpeechSpan>) -> Vec<SpeechEntityHighlight> {
    spans
        .into_iter()
        .map(|sp| {
            let kind = sp.kind.as_str().to_string();
            let (target_type, normalized_value, preview_title, preview_summary) = match kind.as_str() {
                "project" => (
                    Some("project".to_string()),
                    sp.target_id.clone(),
                    sp.target_label.clone(),
                    "RSシステム 行政事業レビュー事業".to_string(),
                ),
                "recipient" => (
                    Some("recipient".to_string()),
                    sp.target_id.clone(),
                    sp.target_label.clone(),
                    format!(
                        "法人番号 {}",
                        sp.target_id.as_deref().unwrap_or_default()
                    ),
                ),
                "amount" => {
                    let yen = sp.normalized_yen.unwrap_or(0);
                    (
                        None,
                        Some(yen.to_string()),
                        format_yen_short(yen),
                        format!("{yen}円"),
                    )
                }
                "statute" => (
                    Some("statute".to_string()),
                    sp.target_id.clone(),
                    sp.text.clone(),
                    "法令条文参照".to_string(),
                ),
                _ => (
                    Some("past_answer".to_string()),
                    None,
                    sp.text.clone(),
                    "過去答弁・政府見解の引用".to_string(),
                ),
            };

            SpeechEntityHighlight {
                start_char: sp.start_char,
                end_char: sp.end_char,
                kind,
                matched_text: sp.text,
                normalized_value,
                target_type,
                target_id: sp.target_id,
                fiscal_year: None,
                preview_title,
                preview_summary,
                confidence: sp.confidence,
            }
        })
        .collect()
}

pub async fn get_speech_detail(
    pool: &PgPool,
    speech_id: &str,
) -> AppResult<SpeechDetailResponse> {
    let row = sqlx::query(
        r#"
        SELECT
            speech_id, issue_id, session_number, house, meeting_name, meeting_date,
            speech_order, speaker, speaker_yomi, speaker_group, speaker_position,
            speaker_role, speech_text, speech_url, extracted_refs_json
        FROM diet_speeches
        WHERE speech_id = $1
        "#,
    )
    .bind(speech_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load speech: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Speech not found: {speech_id}")))?;

    let issue_id: String = row.try_get("issue_id").unwrap_or_default();
    let speech_order: i32 = row.try_get("speech_order").unwrap_or(0);
    let speech_text: String = row.try_get("speech_text").unwrap_or_default();
    let stored_refs_val: Value = row
        .try_get::<Value, _>("extracted_refs_json")
        .unwrap_or(Value::Array(Vec::new()));

    let speech = SpeechDetail {
        speech_id: row.try_get("speech_id").unwrap_or_default(),
        issue_id: issue_id.clone(),
        session_number: row.try_get("session_number").unwrap_or(0),
        house: row.try_get("house").unwrap_or_default(),
        meeting_name: row.try_get("meeting_name").unwrap_or_default(),
        meeting_date: row.try_get("meeting_date").unwrap_or_default(),
        speech_order,
        speaker: row.try_get("speaker").unwrap_or_default(),
        speaker_yomi: row.try_get("speaker_yomi").unwrap_or_default(),
        speaker_group: row.try_get("speaker_group").unwrap_or_default(),
        speaker_position: row.try_get("speaker_position").unwrap_or_default(),
        speaker_role: row.try_get("speaker_role").unwrap_or_default(),
        speech_text: speech_text.clone(),
        speech_url: row.try_get("speech_url").unwrap_or_default(),
    };

    let meeting_fut = sqlx::query(
        r#"
        SELECT issue_id, session_number, house, meeting_name, issue_number,
               meeting_date, closing, speech_count, meeting_url, pdf_url
        FROM diet_meetings
        WHERE issue_id = $1
        "#,
    )
    .bind(&issue_id)
    .fetch_optional(pool);

    let prev_fut = sqlx::query_scalar::<_, String>(
        "SELECT speech_id FROM diet_speeches WHERE issue_id = $1 AND speech_order < $2 ORDER BY speech_order DESC LIMIT 1",
    )
    .bind(&issue_id)
    .bind(speech_order)
    .fetch_optional(pool);

    let next_fut = sqlx::query_scalar::<_, String>(
        "SELECT speech_id FROM diet_speeches WHERE issue_id = $1 AND speech_order > $2 ORDER BY speech_order ASC LIMIT 1",
    )
    .bind(&issue_id)
    .bind(speech_order)
    .fetch_optional(pool);

    let refs_fut = sqlx::query(
        r#"
        SELECT target_type, target_id, fiscal_year, ref_label, snippet, confidence
        FROM cross_references
        WHERE source_type = 'speech' AND source_id = $1
        ORDER BY confidence DESC, id ASC
        "#,
    )
    .bind(speech_id)
    .fetch_all(pool);

    let (meeting_row, prev_speech_id, next_speech_id, ref_rows) =
        tokio::try_join!(meeting_fut, prev_fut, next_fut, refs_fut)
            .map_err(|e| AppError::Internal(format!("Failed to load speech metadata: {e}")))?;

    let meeting = meeting_row.map(|m| MeetingSummary {
        issue_id: m.try_get("issue_id").unwrap_or_default(),
        session_number: m.try_get("session_number").unwrap_or(0),
        house: m.try_get("house").unwrap_or_default(),
        meeting_name: m.try_get("meeting_name").unwrap_or_default(),
        issue_number: m.try_get("issue_number").unwrap_or_default(),
        meeting_date: m.try_get("meeting_date").unwrap_or_default(),
        closing: m.try_get("closing").unwrap_or(false),
        speech_count: m.try_get("speech_count").unwrap_or(0),
        meeting_url: m.try_get("meeting_url").unwrap_or_default(),
        pdf_url: m.try_get("pdf_url").unwrap_or_default(),
    });

    // Prefer precomputed extracted_refs_json; fall back to on-the-fly static analyzer if empty
    let entities: Vec<SpeechEntityHighlight> =
        match serde_json::from_value::<Vec<SpeechEntityHighlight>>(stored_refs_val) {
            Ok(list) if !list.is_empty() => list,
            _ => spans_to_entity_highlights(analyze_speech(&speech_text, None)),
        };

    let references: Vec<CrossRefItem> = ref_rows
        .into_iter()
        .map(|r| CrossRefItem {
            target_type: r.try_get("target_type").unwrap_or_default(),
            target_id: r.try_get("target_id").unwrap_or_default(),
            fiscal_year: r.try_get("fiscal_year").ok().flatten(),
            ref_label: r.try_get("ref_label").unwrap_or_default(),
            snippet: r.try_get("snippet").unwrap_or_default(),
            confidence: r.try_get("confidence").unwrap_or(0.0),
        })
        .collect();

    Ok(SpeechDetailResponse {
        speech,
        meeting,
        prev_speech_id,
        next_speech_id,
        entities,
        references,
    })
}

#[derive(Debug, Clone, Default)]
pub struct MeetingListQuery {
    pub session: Option<i32>,
    pub house: Option<String>,
    pub meeting_name: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list_meetings(pool: &PgPool, q: &MeetingListQuery) -> AppResult<MeetingListResponse> {
    let limit = q.limit.clamp(1, 200);
    let offset = q.offset.max(0);

    let apply_where = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE 1=1");
        if let Some(s) = q.session {
            qb.push(" AND session_number = ").push_bind(s);
        }
        if let Some(h) = q.house.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND house = ").push_bind(h.to_string());
        }
        if let Some(m) = q
            .meeting_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            qb.push(" AND meeting_name = ").push_bind(m.to_string());
        }
        if let Some(df) = q.date_from.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND meeting_date >= ").push_bind(df.to_string());
        }
        if let Some(dt) = q.date_to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND meeting_date <= ").push_bind(dt.to_string());
        }
    };

    let mut cqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT COUNT(*)::bigint FROM diet_meetings");
    apply_where(&mut cqb);
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Meeting count failed: {e}")))?;

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT issue_id, session_number, house, meeting_name, issue_number,
               meeting_date, closing, speech_count, meeting_url, pdf_url
        FROM diet_meetings
        "#,
    );
    apply_where(&mut qb);
    qb.push(" ORDER BY meeting_date DESC, session_number DESC, issue_id DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Meeting list failed: {e}")))?;

    let items = rows
        .into_iter()
        .map(|m| MeetingSummary {
            issue_id: m.try_get("issue_id").unwrap_or_default(),
            session_number: m.try_get("session_number").unwrap_or(0),
            house: m.try_get("house").unwrap_or_default(),
            meeting_name: m.try_get("meeting_name").unwrap_or_default(),
            issue_number: m.try_get("issue_number").unwrap_or_default(),
            meeting_date: m.try_get("meeting_date").unwrap_or_default(),
            closing: m.try_get("closing").unwrap_or(false),
            speech_count: m.try_get("speech_count").unwrap_or(0),
            meeting_url: m.try_get("meeting_url").unwrap_or_default(),
            pdf_url: m.try_get("pdf_url").unwrap_or_default(),
        })
        .collect();

    Ok(MeetingListResponse { total, items })
}

pub async fn get_meeting_detail(
    pool: &PgPool,
    issue_id: &str,
) -> AppResult<MeetingDetailResponse> {
    let mrow = sqlx::query(
        r#"
        SELECT issue_id, session_number, house, meeting_name, issue_number,
               meeting_date, closing, speech_count, meeting_url, pdf_url
        FROM diet_meetings
        WHERE issue_id = $1
        "#,
    )
    .bind(issue_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load meeting: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Meeting not found: {issue_id}")))?;

    let meeting = MeetingSummary {
        issue_id: mrow.try_get("issue_id").unwrap_or_default(),
        session_number: mrow.try_get("session_number").unwrap_or(0),
        house: mrow.try_get("house").unwrap_or_default(),
        meeting_name: mrow.try_get("meeting_name").unwrap_or_default(),
        issue_number: mrow.try_get("issue_number").unwrap_or_default(),
        meeting_date: mrow.try_get("meeting_date").unwrap_or_default(),
        closing: mrow.try_get("closing").unwrap_or(false),
        speech_count: mrow.try_get("speech_count").unwrap_or(0),
        meeting_url: mrow.try_get("meeting_url").unwrap_or_default(),
        pdf_url: mrow.try_get("pdf_url").unwrap_or_default(),
    };

    let speeches_fut = sqlx::query(
        r#"
        SELECT
            speech_id, speech_order, speaker, speaker_group, speaker_position, speaker_role,
            LEFT(speech_text, 220) AS excerpt,
            char_length(speech_text)::bigint AS speech_length,
            jsonb_array_length(extracted_refs_json)::bigint AS ref_count
        FROM diet_speeches
        WHERE issue_id = $1
        ORDER BY speech_order ASC
        "#,
    )
    .bind(issue_id)
    .fetch_all(pool);

    let related_fut = sqlx::query(
        r#"
        SELECT
            c.target_type, c.target_id, MAX(c.fiscal_year) AS fiscal_year,
            MAX(c.ref_label) AS ref_label, COUNT(*)::bigint AS mention_count
        FROM cross_references c
        JOIN diet_speeches s ON s.speech_id = c.source_id
        WHERE c.source_type = 'speech' AND s.issue_id = $1 AND c.target_type = 'project'
        GROUP BY c.target_type, c.target_id
        ORDER BY mention_count DESC
        LIMIT 30
        "#,
    )
    .bind(issue_id)
    .fetch_all(pool);

    let (speech_rows, rel_rows) = tokio::try_join!(speeches_fut, related_fut)
        .map_err(|e| AppError::Internal(format!("Failed to load meeting speeches: {e}")))?;

    let speeches = speech_rows
        .into_iter()
        .map(|r| MeetingSpeechItem {
            speech_id: r.try_get("speech_id").unwrap_or_default(),
            speech_order: r.try_get("speech_order").unwrap_or(0),
            speaker: r.try_get("speaker").unwrap_or_default(),
            speaker_group: r.try_get("speaker_group").unwrap_or_default(),
            speaker_position: r.try_get("speaker_position").unwrap_or_default(),
            speaker_role: r.try_get("speaker_role").unwrap_or_default(),
            excerpt: r
                .try_get::<String, _>("excerpt")
                .unwrap_or_default()
                .replace(['\r', '\n'], " "),
            speech_length: r.try_get("speech_length").unwrap_or(0),
            ref_count: r.try_get("ref_count").unwrap_or(0),
        })
        .collect();

    let related_projects = rel_rows
        .into_iter()
        .map(|r| MeetingRelatedProject {
            target_type: r.try_get("target_type").unwrap_or_default(),
            target_id: r.try_get("target_id").unwrap_or_default(),
            fiscal_year: r.try_get("fiscal_year").ok().flatten(),
            ref_label: r.try_get("ref_label").unwrap_or_default(),
            mention_count: r.try_get("mention_count").unwrap_or(0),
        })
        .collect();

    Ok(MeetingDetailResponse {
        meeting,
        speeches,
        related_projects,
    })
}

#[derive(Debug, Clone, Default)]
pub struct QuestionListQuery {
    pub session: Option<i32>,
    pub house: Option<String>,
    pub submitter: Option<String>,
    pub q: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

pub async fn list_questions(
    pool: &PgPool,
    q: &QuestionListQuery,
) -> AppResult<QuestionListResponse> {
    let limit = q.limit.clamp(1, 100);
    let offset = q.offset.max(0);
    let pgr_q = q
        .q
        .as_deref()
        .map(prepare_pgroonga_query)
        .filter(|s| !s.is_empty());

    match list_questions_inner(pool, q, pgr_q.as_deref(), limit, offset, true).await {
        Ok(res) => Ok(res),
        Err(_) if pgr_q.is_some() => {
            list_questions_inner(pool, q, pgr_q.as_deref(), limit, offset, false).await
        }
        Err(e) => Err(e),
    }
}

async fn list_questions_inner(
    pool: &PgPool,
    q: &QuestionListQuery,
    pgr_q: Option<&str>,
    limit: i64,
    offset: i64,
    use_query_syntax: bool,
) -> AppResult<QuestionListResponse> {
    let op = if use_query_syntax { "&@~" } else { "&@" };
    let tokens = pgr_q.map(split_query_tokens).unwrap_or_default();

    let apply_where = |qb: &mut QueryBuilder<'_, Postgres>| {
        qb.push(" WHERE 1=1");
        if let Some(s) = q.session {
            qb.push(" AND session_number = ").push_bind(s);
        }
        if let Some(h) = q.house.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            qb.push(" AND house = ").push_bind(h.to_string());
        }
        if let Some(sub) = q.submitter.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let pat = format!("%{}%", escape_ilike(sub));
            qb.push(" AND submitter ILIKE ")
                .push_bind(pat)
                .push(" ESCAPE '\\'");
        }
        if let Some(kw) = pgr_q {
            qb.push(" AND (title ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR question_text ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR answer_text ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(" OR submitter ")
                .push(op)
                .push(" ")
                .push_bind(kw.to_string())
                .push(")");
        }
    };

    let mut cqb: QueryBuilder<'_, Postgres> =
        QueryBuilder::new("SELECT COUNT(*)::bigint FROM diet_questions");
    apply_where(&mut cqb);
    let total: i64 = cqb
        .build_query_scalar()
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Question count failed: {e}")))?;

    let mut qb: QueryBuilder<'_, Postgres> = QueryBuilder::new(
        r#"
        SELECT
            question_id, session_number, house, question_number, title, submitter,
            submitter_group, submitted_date, answered_date,
            (answer_text <> '') AS has_answer,
            LEFT(CASE WHEN question_text <> '' THEN question_text ELSE title END, 320) AS head
        FROM diet_questions
        "#,
    );
    apply_where(&mut qb);
    qb.push(" ORDER BY session_number DESC, question_number DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb
        .build()
        .fetch_all(pool)
        .await
        .map_err(|e| AppError::Internal(format!("Question list failed: {e}")))?;

    let sessions: Vec<i32> = sqlx::query_scalar(
        "SELECT DISTINCT session_number FROM diet_questions ORDER BY session_number DESC",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let items = rows
        .into_iter()
        .map(|r| {
            let head: String = r.try_get("head").unwrap_or_default();
            QuestionListItem {
                question_id: r.try_get("question_id").unwrap_or_default(),
                session_number: r.try_get("session_number").unwrap_or(0),
                house: r.try_get("house").unwrap_or_default(),
                question_number: r.try_get("question_number").unwrap_or(0),
                title: r.try_get("title").unwrap_or_default(),
                submitter: r.try_get("submitter").unwrap_or_default(),
                submitter_group: r.try_get("submitter_group").unwrap_or_default(),
                submitted_date: r.try_get("submitted_date").unwrap_or_default(),
                answered_date: r.try_get("answered_date").unwrap_or_default(),
                has_answer: r.try_get("has_answer").unwrap_or(false),
                snippet_html: make_fallback_snippet(&head, &tokens, 80),
            }
        })
        .collect();

    Ok(QuestionListResponse {
        total,
        sessions,
        items,
    })
}

pub async fn get_question_detail(
    pool: &PgPool,
    question_id: &str,
) -> AppResult<QuestionDetailResponse> {
    let r = sqlx::query(
        r#"
        SELECT
            question_id, session_number, house, question_number, title, submitter,
            submitter_group, submitted_date, answered_date, question_text, answer_text,
            source_url, answer_url
        FROM diet_questions
        WHERE question_id = $1
        "#,
    )
    .bind(question_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::Internal(format!("Failed to load question: {e}")))?
    .ok_or_else(|| AppError::NotFound(format!("Question not found: {question_id}")))?;

    let q_text: String = r.try_get("question_text").unwrap_or_default();
    let a_text: String = r.try_get("answer_text").unwrap_or_default();
    let title: String = r.try_get("title").unwrap_or_default();

    let question = QuestionDetail {
        question_id: r.try_get("question_id").unwrap_or_default(),
        session_number: r.try_get("session_number").unwrap_or(0),
        house: r.try_get("house").unwrap_or_default(),
        question_number: r.try_get("question_number").unwrap_or(0),
        title: title.clone(),
        submitter: r.try_get("submitter").unwrap_or_default(),
        submitter_group: r.try_get("submitter_group").unwrap_or_default(),
        submitted_date: r.try_get("submitted_date").unwrap_or_default(),
        answered_date: r.try_get("answered_date").unwrap_or_default(),
        question_text: q_text.clone(),
        answer_text: a_text.clone(),
        source_url: r.try_get("source_url").unwrap_or_default(),
        answer_url: r.try_get("answer_url").unwrap_or_default(),
    };

    let combined = format!("{q_text}\n{a_text}");
    let entities = spans_to_entity_highlights(analyze_speech(&combined, None));

    let ref_rows = sqlx::query(
        r#"
        SELECT target_type, target_id, fiscal_year, ref_label, snippet, confidence
        FROM cross_references
        WHERE source_type = 'question' AND source_id = $1
        ORDER BY confidence DESC
        LIMIT 20
        "#,
    )
    .bind(question_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    let related_projects: Vec<CrossRefItem> = ref_rows
        .into_iter()
        .map(|rr| CrossRefItem {
            target_type: rr.try_get("target_type").unwrap_or_default(),
            target_id: rr.try_get("target_id").unwrap_or_default(),
            fiscal_year: rr.try_get("fiscal_year").ok().flatten(),
            ref_label: rr.try_get("ref_label").unwrap_or_default(),
            snippet: rr.try_get("snippet").unwrap_or_default(),
            confidence: rr.try_get("confidence").unwrap_or(0.0),
        })
        .collect();

    // Find topically related Diet speeches via PGroonga on question title keywords
    let clean_title = title
        .trim_end_matches("に関する質問主意書")
        .trim_end_matches("質問主意書")
        .trim();
    let related_speeches: Vec<RelatedSpeechRef> = if clean_title.chars().count() >= 4 {
        let pgr = prepare_pgroonga_query(clean_title);
        let sp_rows = sqlx::query(
            r#"
            SELECT
                speech_id, issue_id, session_number, house, meeting_name, meeting_date,
                speaker, speaker_group, speaker_position, LEFT(speech_text, 180) AS snippet,
                pgroonga_score(tableoid, ctid)::double precision AS score
            FROM diet_speeches
            WHERE speech_text &@ $1
            ORDER BY score DESC, meeting_date DESC
            LIMIT 8
            "#,
        )
        .bind(&pgr)
        .fetch_all(pool)
        .await
        .unwrap_or_default();

        sp_rows
            .into_iter()
            .map(|sr| RelatedSpeechRef {
                speech_id: sr.try_get("speech_id").unwrap_or_default(),
                issue_id: sr.try_get("issue_id").unwrap_or_default(),
                session_number: sr.try_get("session_number").unwrap_or(0),
                house: sr.try_get("house").unwrap_or_default(),
                meeting_name: sr.try_get("meeting_name").unwrap_or_default(),
                meeting_date: sr.try_get("meeting_date").unwrap_or_default(),
                speaker: sr.try_get("speaker").unwrap_or_default(),
                speaker_group: sr.try_get("speaker_group").unwrap_or_default(),
                speaker_position: sr.try_get("speaker_position").unwrap_or_default(),
                ref_label: clean_title.to_string(),
                snippet: sr
                    .try_get::<String, _>("snippet")
                    .unwrap_or_default()
                    .replace(['\r', '\n'], " "),
                confidence: 0.75,
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(QuestionDetailResponse {
        question,
        entities,
        related_projects,
        related_speeches,
    })
}
