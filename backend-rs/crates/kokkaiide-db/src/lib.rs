//! PostgreSQL 17 + PGroonga 4 query layer and high-speed parallel bulk ingester for KokkaiIDE.

pub mod analytics;
pub mod budgets;
pub mod diagnostics;
pub mod ingest;
pub mod pool;
pub mod projects;
pub mod recipients;
pub mod search;
pub mod speeches;
pub mod text_utils;
pub mod workspace;

pub use analytics::{get_analytics_overview, invalidate_analytics_cache};
pub use budgets::{list_budgets, BudgetListQuery};
pub use diagnostics::{list_diagnostics, DiagnosticsQuery};
pub use ingest::{ingest_all_from_data_dir, IngestReport};
pub use pool::{
    create_pool, get_available_fiscal_years, get_health, get_latest_fiscal_year, get_meta_map,
    get_stats, set_meta, DEFAULT_DATABASE_URL,
};
pub use projects::{
    get_project_detail, get_project_diff, get_project_money_graph, get_projects_tree,
    list_projects, ProjectListQuery,
};
pub use recipients::{get_recipient_detail, list_recipients, RecipientListQuery};
pub use search::{
    search_budgets, search_projects, search_questions, search_recipients, search_speeches,
    unified_search, SearchParams,
};
pub use speeches::{
    get_meeting_detail, get_question_detail, get_speech_detail, list_meetings, list_questions,
    list_speeches, MeetingListQuery, QuestionListQuery, SpeechListQuery,
};
pub use sqlx::PgPool;
pub use workspace::{
    clear_history, create_annotation, create_workspace_project, delete_annotation,
    delete_workspace_project, get_preferences, list_annotations, list_history,
    list_workspace_projects, record_history, update_annotation, update_preferences,
    update_workspace_project, AnnotationFilter,
};
