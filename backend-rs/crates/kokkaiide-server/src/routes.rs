//! Complete Axum 0.8 REST & SSE router implementing every endpoint in `docs/API_CONTRACT.md`.

use std::convert::Infallible;
use std::time::Duration;

use axum::{
    extract::{Path, Query, State},
    http::{StatusCode, Uri},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{get, patch, post},
    Json, Router,
};
use kokkaiide_ai::{
    check_draft, create_session, delete_session, get_session_with_messages, list_sessions,
    update_session,
};
use kokkaiide_db::{
    clear_history, create_annotation, create_workspace_project, delete_annotation,
    delete_workspace_project, get_analytics_overview, get_health, get_meeting_detail,
    get_preferences, get_project_detail, get_project_diff, get_project_money_graph,
    get_projects_tree, get_question_detail, get_recipient_detail, get_speech_detail, get_stats,
    list_annotations, list_budgets, list_diagnostics, list_history, list_meetings, list_projects,
    list_questions, list_recipients, list_speeches, list_workspace_projects, record_history,
    unified_search, update_annotation, update_preferences, update_workspace_project,
    AnnotationFilter, BudgetListQuery, DiagnosticsQuery, MeetingListQuery, ProjectListQuery,
    QuestionListQuery, RecipientListQuery, SearchParams, SpeechListQuery,
};
use kokkaiide_models::{
    validate_corporate_number, validate_fiscal_year, validate_optional_date, validate_resource_id,
    ActivityHistoryCreateRequest, ActivityHistoryItemResponse, ActivityHistoryListResponse,
    AiChatRequest, AiSessionCreateRequest, AiSessionDetailResponse, AiSessionListResponse,
    AiSessionResponse, AiSessionUpdateRequest, AiSettingsResponse, AiSettingsUpdateRequest,
    AiStatusResponse, AnalyticsOverviewResponse, AppResult, BudgetListResponse,
    ClearHistoryResponse, DeleteResponse, DiagnosticsListResponse, DraftCheckRequest,
    DraftCheckResponse, HealthResponse, MeetingDetailResponse, MeetingListResponse,
    MoneyGraphResponse, PreferencesResponse, PreferencesUpdateRequest, ProjectDetailResponse,
    ProjectDiffResponse, ProjectListResponse, ProjectTreeResponse, QuestionDetailResponse,
    QuestionListResponse, RecipientDetailResponse, RecipientListResponse, SearchResponse,
    SpeechDetailResponse, SpeechListResponse, StatsResponse, WorkspaceAnnotationCreateRequest,
    WorkspaceAnnotationListResponse, WorkspaceAnnotationResponse, WorkspaceAnnotationUpdateRequest,
    WorkspaceProjectCreateRequest, WorkspaceProjectListResponse, WorkspaceProjectResponse,
    WorkspaceProjectUpdateRequest,
};
use serde::Deserialize;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;

use crate::state::AppState;
use crate::static_files::{build_cors_layer, serve_spa_dir};

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        // 1. System & Stats
        .route("/api/health", get(handle_health))
        .route("/api/stats", get(handle_stats))
        // 2. Unified PGroonga Search
        .route("/api/search", get(handle_search))
        // 3. RS Projects, Tree, Money Call Graph & YoY Diff
        .route("/api/projects", get(handle_list_projects))
        .route("/api/projects/tree", get(handle_projects_tree))
        .route("/api/projects/{project_id}", get(handle_project_detail))
        .route(
            "/api/projects/{project_id}/money-graph",
            get(handle_project_money_graph),
        )
        .route("/api/projects/{project_id}/diff", get(handle_project_diff))
        // 4. Corporate-number Recipients (Find All References)
        .route("/api/recipients", get(handle_list_recipients))
        .route(
            "/api/recipients/{corporate_number}",
            get(handle_recipient_detail),
        )
        // 5. Diet Speeches & Meetings
        .route("/api/speeches", get(handle_list_speeches))
        .route("/api/speeches/{speech_id}", get(handle_speech_detail))
        .route("/api/meetings", get(handle_list_meetings))
        .route("/api/meetings/{issue_id}", get(handle_meeting_detail))
        // 6. Diet Questions & Answers
        .route("/api/questions", get(handle_list_questions))
        .route("/api/questions/{question_id}", get(handle_question_detail))
        // 7. MOF Budgets
        .route("/api/budgets", get(handle_list_budgets))
        // 8. Diagnostics (Linter Problem Panel)
        .route("/api/diagnostics", get(handle_list_diagnostics))
        // 9. Analytics Overview
        .route("/api/analytics/overview", get(handle_analytics_overview))
        // 10. Workspace Projects, Annotations, History & Preferences
        .route(
            "/api/workspace/projects",
            get(handle_list_ws_projects).post(handle_create_ws_project),
        )
        .route(
            "/api/workspace/projects/{id}",
            patch(handle_update_ws_project).delete(handle_delete_ws_project),
        )
        .route(
            "/api/workspace/annotations",
            get(handle_list_annotations).post(handle_create_annotation),
        )
        .route(
            "/api/workspace/annotations/{id}",
            patch(handle_update_annotation).delete(handle_delete_annotation),
        )
        .route(
            "/api/history",
            get(handle_list_history)
                .post(handle_create_history)
                .delete(handle_clear_history),
        )
        .route(
            "/api/preferences",
            get(handle_get_preferences).put(handle_update_preferences),
        )
        // 11. AI RAG Assistant, Sessions & Draft Consistency Checker
        .route("/api/ai/status", get(handle_ai_status))
        .route(
            "/api/ai/settings",
            get(handle_ai_get_settings).put(handle_ai_update_settings),
        )
        .route(
            "/api/ai/sessions",
            get(handle_ai_list_sessions).post(handle_ai_create_session),
        )
        .route(
            "/api/ai/sessions/{id}",
            get(handle_ai_get_session)
                .patch(handle_ai_update_session)
                .delete(handle_ai_delete_session),
        )
        .route("/api/ai/chat", post(handle_ai_chat))
        .route("/api/ai/check-draft", post(handle_ai_check_draft));

    api.fallback(handle_spa_fallback)
        .with_state(state)
        .layer(CompressionLayer::new())
        .layer(build_cors_layer())
        .layer(TraceLayer::new_for_http())
}

// ---------------------------------------------------------------------------
// Query Parameter Structs
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
struct SearchQueryParams {
    #[serde(default)]
    q: String,
    #[serde(default)]
    scope: String,
    fiscal_year: Option<i32>,
    ministry: Option<String>,
    house: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct ProjectsQueryParams {
    fiscal_year: Option<i32>,
    #[serde(default)]
    all_years: bool,
    ministry: Option<String>,
    bureau: Option<String>,
    is_fund: Option<bool>,
    q: Option<String>,
    sort: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct ProjectsTreeParams {
    fiscal_year: Option<i32>,
    is_fund: Option<bool>,
    q: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FiscalYearParam {
    fiscal_year: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
struct ProjectDiffParams {
    from_year: Option<i32>,
    to_year: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
struct RecipientsQueryParams {
    q: Option<String>,
    fiscal_year: Option<i32>,
    ministry: Option<String>,
    #[serde(default)]
    only_single_bid: bool,
    sort: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct SpeechesQueryParams {
    session: Option<i32>,
    house: Option<String>,
    meeting_name: Option<String>,
    speaker: Option<String>,
    speaker_group: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct MeetingsQueryParams {
    session: Option<i32>,
    house: Option<String>,
    meeting_name: Option<String>,
    date_from: Option<String>,
    date_to: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct QuestionsQueryParams {
    session: Option<i32>,
    house: Option<String>,
    submitter: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct BudgetsQueryParams {
    fiscal_year: Option<i32>,
    budget_type: Option<String>,
    account_type: Option<String>,
    ministry: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct DiagnosticsQueryParams {
    rule_code: Option<String>,
    severity: Option<String>,
    ministry: Option<String>,
    fiscal_year: Option<i32>,
    target_type: Option<String>,
    target_id: Option<String>,
    q: Option<String>,
    limit: Option<i64>,
    #[serde(default)]
    offset: i64,
}

#[derive(Debug, Default, Deserialize)]
struct IncludeArchivedParam {
    #[serde(default)]
    include_archived: bool,
}

#[derive(Debug, Default, Deserialize)]
struct AnnotationsQueryParams {
    workspace_project_id: Option<String>,
    target_type: Option<String>,
    target_id: Option<String>,
    fiscal_year: Option<i32>,
}

#[derive(Debug, Default, Deserialize)]
struct HistoryQueryParams {
    kind: Option<String>,
    limit: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
struct AiSessionsQueryParams {
    workspace_project_id: Option<String>,
    #[serde(default)]
    include_archived: bool,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn handle_spa_fallback(State(state): State<AppState>, uri: Uri) -> Response {
    serve_spa_dir(&state.config.frontend_dist_dir, &uri).await
}

async fn handle_health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(get_health(&state.pool).await)
}

async fn handle_stats(State(state): State<AppState>) -> AppResult<Json<StatsResponse>> {
    Ok(Json(get_stats(&state.pool).await?))
}

async fn handle_search(
    State(state): State<AppState>,
    Query(p): Query<SearchQueryParams>,
) -> AppResult<Json<SearchResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    let resp = unified_search(
        &state.pool,
        &SearchParams {
            q: p.q,
            scope: p.scope,
            fiscal_year: p.fiscal_year,
            ministry: p.ministry,
            house: p.house,
            limit: p.limit,
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_list_projects(
    State(state): State<AppState>,
    Query(p): Query<ProjectsQueryParams>,
) -> AppResult<Json<ProjectListResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    let resp = list_projects(
        &state.pool,
        &ProjectListQuery {
            fiscal_year: p.fiscal_year,
            all_years: p.all_years,
            ministry: p.ministry,
            bureau: p.bureau,
            is_fund: p.is_fund,
            q: p.q,
            sort: p.sort,
            limit: p.limit.unwrap_or(50),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_projects_tree(
    State(state): State<AppState>,
    Query(p): Query<ProjectsTreeParams>,
) -> AppResult<Json<ProjectTreeResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    Ok(Json(
        get_projects_tree(&state.pool, p.fiscal_year, p.is_fund, p.q.as_deref()).await?,
    ))
}

async fn handle_project_detail(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Query(p): Query<FiscalYearParam>,
) -> AppResult<Json<ProjectDetailResponse>> {
    let pid = validate_resource_id(&project_id, "project_id")?;
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    Ok(Json(get_project_detail(&state.pool, &pid, p.fiscal_year).await?))
}

async fn handle_project_money_graph(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Query(p): Query<FiscalYearParam>,
) -> AppResult<Json<MoneyGraphResponse>> {
    let pid = validate_resource_id(&project_id, "project_id")?;
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    Ok(Json(
        get_project_money_graph(&state.pool, &pid, p.fiscal_year).await?,
    ))
}

async fn handle_project_diff(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    Query(p): Query<ProjectDiffParams>,
) -> AppResult<Json<ProjectDiffResponse>> {
    let pid = validate_resource_id(&project_id, "project_id")?;
    if let Some(fy) = p.from_year {
        validate_fiscal_year(fy)?;
    }
    if let Some(ty) = p.to_year {
        validate_fiscal_year(ty)?;
    }
    Ok(Json(
        get_project_diff(&state.pool, &pid, p.from_year, p.to_year).await?,
    ))
}

async fn handle_list_recipients(
    State(state): State<AppState>,
    Query(p): Query<RecipientsQueryParams>,
) -> AppResult<Json<RecipientListResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    let resp = list_recipients(
        &state.pool,
        &RecipientListQuery {
            q: p.q,
            fiscal_year: p.fiscal_year,
            ministry: p.ministry,
            only_single_bid: p.only_single_bid,
            sort: p.sort,
            limit: p.limit.unwrap_or(50),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_recipient_detail(
    State(state): State<AppState>,
    Path(corporate_number): Path<String>,
    Query(p): Query<FiscalYearParam>,
) -> AppResult<Json<RecipientDetailResponse>> {
    let cn = validate_corporate_number(&corporate_number)?;
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    Ok(Json(
        get_recipient_detail(&state.pool, &cn, p.fiscal_year).await?,
    ))
}

async fn handle_list_speeches(
    State(state): State<AppState>,
    Query(p): Query<SpeechesQueryParams>,
) -> AppResult<Json<SpeechListResponse>> {
    let date_from = validate_optional_date(p.date_from.as_deref(), "date_from")?;
    let date_to = validate_optional_date(p.date_to.as_deref(), "date_to")?;
    let resp = list_speeches(
        &state.pool,
        &SpeechListQuery {
            session: p.session,
            house: p.house,
            meeting_name: p.meeting_name,
            speaker: p.speaker,
            speaker_group: p.speaker_group,
            date_from,
            date_to,
            q: p.q,
            limit: p.limit.unwrap_or(30),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_speech_detail(
    State(state): State<AppState>,
    Path(speech_id): Path<String>,
) -> AppResult<Json<SpeechDetailResponse>> {
    let sid = validate_resource_id(&speech_id, "speech_id")?;
    Ok(Json(get_speech_detail(&state.pool, &sid).await?))
}

async fn handle_list_meetings(
    State(state): State<AppState>,
    Query(p): Query<MeetingsQueryParams>,
) -> AppResult<Json<MeetingListResponse>> {
    let date_from = validate_optional_date(p.date_from.as_deref(), "date_from")?;
    let date_to = validate_optional_date(p.date_to.as_deref(), "date_to")?;
    let resp = list_meetings(
        &state.pool,
        &MeetingListQuery {
            session: p.session,
            house: p.house,
            meeting_name: p.meeting_name,
            date_from,
            date_to,
            limit: p.limit.unwrap_or(40),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_meeting_detail(
    State(state): State<AppState>,
    Path(issue_id): Path<String>,
) -> AppResult<Json<MeetingDetailResponse>> {
    let iid = validate_resource_id(&issue_id, "issue_id")?;
    Ok(Json(get_meeting_detail(&state.pool, &iid).await?))
}

async fn handle_list_questions(
    State(state): State<AppState>,
    Query(p): Query<QuestionsQueryParams>,
) -> AppResult<Json<QuestionListResponse>> {
    let resp = list_questions(
        &state.pool,
        &QuestionListQuery {
            session: p.session,
            house: p.house,
            submitter: p.submitter,
            q: p.q,
            limit: p.limit.unwrap_or(30),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_question_detail(
    State(state): State<AppState>,
    Path(question_id): Path<String>,
) -> AppResult<Json<QuestionDetailResponse>> {
    let qid = validate_resource_id(&question_id, "question_id")?;
    Ok(Json(get_question_detail(&state.pool, &qid).await?))
}

async fn handle_list_budgets(
    State(state): State<AppState>,
    Query(p): Query<BudgetsQueryParams>,
) -> AppResult<Json<BudgetListResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    let resp = list_budgets(
        &state.pool,
        &BudgetListQuery {
            fiscal_year: p.fiscal_year,
            budget_type: p.budget_type,
            account_type: p.account_type,
            ministry: p.ministry,
            q: p.q,
            limit: p.limit.unwrap_or(100),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_list_diagnostics(
    State(state): State<AppState>,
    Query(p): Query<DiagnosticsQueryParams>,
) -> AppResult<Json<DiagnosticsListResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    let resp = list_diagnostics(
        &state.pool,
        &DiagnosticsQuery {
            rule_code: p.rule_code,
            severity: p.severity,
            ministry: p.ministry,
            fiscal_year: p.fiscal_year,
            target_type: p.target_type,
            target_id: p.target_id,
            q: p.q,
            limit: p.limit.unwrap_or(50),
            offset: p.offset,
        },
    )
    .await?;
    Ok(Json(resp))
}

async fn handle_analytics_overview(
    State(state): State<AppState>,
    Query(p): Query<FiscalYearParam>,
) -> AppResult<Json<AnalyticsOverviewResponse>> {
    if let Some(fy) = p.fiscal_year {
        validate_fiscal_year(fy)?;
    }
    Ok(Json(
        get_analytics_overview(&state.pool, p.fiscal_year).await?,
    ))
}

// Workspace Projects
async fn handle_list_ws_projects(
    State(state): State<AppState>,
    Query(p): Query<IncludeArchivedParam>,
) -> AppResult<Json<WorkspaceProjectListResponse>> {
    let projects = list_workspace_projects(&state.pool, p.include_archived).await?;
    Ok(Json(WorkspaceProjectListResponse { projects }))
}

async fn handle_create_ws_project(
    State(state): State<AppState>,
    Json(req): Json<WorkspaceProjectCreateRequest>,
) -> AppResult<(StatusCode, Json<WorkspaceProjectResponse>)> {
    let project = create_workspace_project(&state.pool, &req).await?;
    Ok((StatusCode::CREATED, Json(WorkspaceProjectResponse { project })))
}

async fn handle_update_ws_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<WorkspaceProjectUpdateRequest>,
) -> AppResult<Json<WorkspaceProjectResponse>> {
    let id = validate_resource_id(&id, "workspace_project_id")?;
    let project = update_workspace_project(&state.pool, &id, &req).await?;
    Ok(Json(WorkspaceProjectResponse { project }))
}

async fn handle_delete_ws_project(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<DeleteResponse>> {
    let id = validate_resource_id(&id, "workspace_project_id")?;
    delete_workspace_project(&state.pool, &id).await?;
    Ok(Json(DeleteResponse { deleted: true, id }))
}

// Workspace Annotations
async fn handle_list_annotations(
    State(state): State<AppState>,
    Query(p): Query<AnnotationsQueryParams>,
) -> AppResult<Json<WorkspaceAnnotationListResponse>> {
    let annotations = list_annotations(
        &state.pool,
        &AnnotationFilter {
            workspace_project_id: p.workspace_project_id,
            target_type: p.target_type,
            target_id: p.target_id,
            fiscal_year: p.fiscal_year,
        },
    )
    .await?;
    Ok(Json(WorkspaceAnnotationListResponse { annotations }))
}

async fn handle_create_annotation(
    State(state): State<AppState>,
    Json(req): Json<WorkspaceAnnotationCreateRequest>,
) -> AppResult<(StatusCode, Json<WorkspaceAnnotationResponse>)> {
    let annotation = create_annotation(&state.pool, &req).await?;
    Ok((
        StatusCode::CREATED,
        Json(WorkspaceAnnotationResponse { annotation }),
    ))
}

async fn handle_update_annotation(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<WorkspaceAnnotationUpdateRequest>,
) -> AppResult<Json<WorkspaceAnnotationResponse>> {
    let id = validate_resource_id(&id, "annotation_id")?;
    let annotation = update_annotation(&state.pool, &id, &req).await?;
    Ok(Json(WorkspaceAnnotationResponse { annotation }))
}

async fn handle_delete_annotation(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<DeleteResponse>> {
    let id = validate_resource_id(&id, "annotation_id")?;
    delete_annotation(&state.pool, &id).await?;
    Ok(Json(DeleteResponse { deleted: true, id }))
}

// Activity History
async fn handle_list_history(
    State(state): State<AppState>,
    Query(p): Query<HistoryQueryParams>,
) -> AppResult<Json<ActivityHistoryListResponse>> {
    let items = list_history(&state.pool, p.kind.as_deref(), p.limit.unwrap_or(50)).await?;
    Ok(Json(ActivityHistoryListResponse { items }))
}

async fn handle_create_history(
    State(state): State<AppState>,
    Json(req): Json<ActivityHistoryCreateRequest>,
) -> AppResult<(StatusCode, Json<ActivityHistoryItemResponse>)> {
    let item = record_history(&state.pool, &req).await?;
    Ok((StatusCode::CREATED, Json(ActivityHistoryItemResponse { item })))
}

async fn handle_clear_history(
    State(state): State<AppState>,
) -> AppResult<Json<ClearHistoryResponse>> {
    clear_history(&state.pool).await?;
    Ok(Json(ClearHistoryResponse { cleared: true }))
}

// Preferences
async fn handle_get_preferences(
    State(state): State<AppState>,
) -> AppResult<Json<PreferencesResponse>> {
    let prefs = get_preferences(&state.pool).await?;
    Ok(Json(PreferencesResponse { prefs }))
}

async fn handle_update_preferences(
    State(state): State<AppState>,
    Json(req): Json<PreferencesUpdateRequest>,
) -> AppResult<Json<PreferencesResponse>> {
    let prefs = update_preferences(&state.pool, &req.prefs).await?;
    Ok(Json(PreferencesResponse { prefs }))
}

// AI RAG & Draft Consistency Checker
async fn handle_ai_status(State(state): State<AppState>) -> AppResult<Json<AiStatusResponse>> {
    Ok(Json(state.ai.get_status().await?))
}

async fn handle_ai_get_settings(
    State(state): State<AppState>,
) -> AppResult<Json<AiSettingsResponse>> {
    Ok(Json(state.ai.get_settings().await?))
}

async fn handle_ai_update_settings(
    State(state): State<AppState>,
    Json(req): Json<AiSettingsUpdateRequest>,
) -> AppResult<Json<AiSettingsResponse>> {
    Ok(Json(state.ai.update_settings(&req).await?))
}

async fn handle_ai_list_sessions(
    State(state): State<AppState>,
    Query(p): Query<AiSessionsQueryParams>,
) -> AppResult<Json<AiSessionListResponse>> {
    let sessions = list_sessions(
        &state.pool,
        p.workspace_project_id.as_deref(),
        p.include_archived,
    )
    .await?;
    Ok(Json(AiSessionListResponse { sessions }))
}

async fn handle_ai_create_session(
    State(state): State<AppState>,
    Json(req): Json<AiSessionCreateRequest>,
) -> AppResult<(StatusCode, Json<AiSessionResponse>)> {
    let session = create_session(&state.pool, &req).await?;
    Ok((StatusCode::CREATED, Json(AiSessionResponse { session })))
}

async fn handle_ai_get_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<AiSessionDetailResponse>> {
    let sid = validate_resource_id(&id, "session_id")?;
    let (session, messages) = get_session_with_messages(&state.pool, &sid).await?;
    Ok(Json(AiSessionDetailResponse { session, messages }))
}

async fn handle_ai_update_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<AiSessionUpdateRequest>,
) -> AppResult<Json<AiSessionResponse>> {
    let sid = validate_resource_id(&id, "session_id")?;
    let session = update_session(&state.pool, &sid, &req).await?;
    Ok(Json(AiSessionResponse { session }))
}

async fn handle_ai_delete_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> AppResult<Json<DeleteResponse>> {
    let sid = validate_resource_id(&id, "session_id")?;
    delete_session(&state.pool, &sid).await?;
    Ok(Json(DeleteResponse {
        deleted: true,
        id: sid,
    }))
}

async fn handle_ai_chat(
    State(state): State<AppState>,
    Json(req): Json<AiChatRequest>,
) -> AppResult<Response> {
    if !req.stream {
        let sync_resp = state.ai.chat_sync(req).await?;
        return Ok(Json(sync_resp).into_response());
    }

    let rx = state.ai.chat_stream(req);
    let stream = ReceiverStream::new(rx).map(|ev| {
        Ok::<Event, Infallible>(Event::default().event(ev.event_name()).data(ev.payload_json()))
    });

    Ok(Sse::new(stream)
        .keep_alive(
            KeepAlive::new()
                .interval(Duration::from_secs(15))
                .text("keep-alive"),
        )
        .into_response())
}

async fn handle_ai_check_draft(
    State(state): State<AppState>,
    Json(req): Json<DraftCheckRequest>,
) -> AppResult<Json<DraftCheckResponse>> {
    Ok(Json(check_draft(&state.pool, &req).await?))
}
