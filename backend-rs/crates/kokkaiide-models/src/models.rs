//! Shared REST & SSE request/response DTOs aligned 1:1 with `docs/API_CONTRACT.md`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

// ===========================================================================
// 1. System & Stats
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthDatabaseStatus {
    pub connected: bool,
    pub pgroonga: bool,
    pub pgroonga_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
    pub version: String,
    pub database: HealthDatabaseStatus,
    pub timestamp: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StatsCounts {
    pub rs_projects: i64,
    pub rs_projects_distinct: i64,
    pub rs_expenditures: i64,
    pub rs_expenditure_links: i64,
    pub rs_kpis: i64,
    pub mof_budgets: i64,
    pub diet_meetings: i64,
    pub diet_speeches: i64,
    pub diet_questions: i64,
    pub cross_references: i64,
    pub diagnostics: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatsResponse {
    pub counts: StatsCounts,
    pub fiscal_years: Vec<i32>,
    pub latest_fiscal_year: Option<i32>,
    pub diet_sessions: Vec<i32>,
    pub houses: Vec<String>,
    pub ministries: Vec<String>,
    pub diagnostics_by_severity: BTreeMap<String, i64>,
    pub diagnostics_by_rule: BTreeMap<String, i64>,
    pub meta: BTreeMap<String, String>,
}

// ===========================================================================
// 2. Unified PGroonga Search
// ===========================================================================

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchTotals {
    pub projects: i64,
    pub speeches: i64,
    pub recipients: i64,
    pub questions: i64,
    pub budgets: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchProjectHit {
    pub fiscal_year: i32,
    pub project_id: String,
    pub ministry: String,
    pub bureau: String,
    pub project_name: String,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
    pub is_fund: bool,
    pub snippet_html: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchSpeechHit {
    pub speech_id: String,
    pub issue_id: String,
    pub session_number: i32,
    pub house: String,
    pub meeting_name: String,
    pub meeting_date: String,
    pub speaker: String,
    pub speaker_group: String,
    pub speaker_position: String,
    pub snippet_html: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRecipientHit {
    pub corporate_number: String,
    pub recipient_name: String,
    pub total_amount: i64,
    pub project_count: i64,
    pub ministry_count: i64,
    pub ministries: Vec<String>,
    pub single_bid_ratio: Option<f64>,
    pub snippet_html: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuestionHit {
    pub question_id: String,
    pub session_number: i32,
    pub house: String,
    pub question_number: i32,
    pub title: String,
    pub submitter: String,
    pub submitted_date: String,
    pub answered_date: String,
    pub snippet_html: String,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchBudgetHit {
    pub id: i64,
    pub fiscal_year: i32,
    pub budget_type: String,
    pub account_type: String,
    pub ministry: String,
    pub organization: String,
    pub item_name: String,
    pub subitem_name: String,
    pub amount: i64,
    pub prev_amount: i64,
    pub diff_amount: i64,
    pub snippet_html: String,
    pub score: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchResults {
    pub projects: Vec<SearchProjectHit>,
    pub speeches: Vec<SearchSpeechHit>,
    pub recipients: Vec<SearchRecipientHit>,
    pub questions: Vec<SearchQuestionHit>,
    pub budgets: Vec<SearchBudgetHit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub query: String,
    pub scope: String,
    pub latency_ms: u64,
    pub total: i64,
    pub totals: SearchTotals,
    pub results: SearchResults,
}

// ===========================================================================
// 3. RS Projects, Money Call Graph & Diff
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectListItem {
    pub fiscal_year: i32,
    pub project_id: String,
    pub ministry: String,
    pub bureau: String,
    pub division: String,
    pub project_name: String,
    pub initial_budget: i64,
    pub supplementary_budget: i64,
    pub carryover: i64,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
    pub next_year_request: i64,
    pub is_fund: bool,
    pub diagnostic_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectListResponse {
    pub fiscal_year: Option<i32>,
    pub available_years: Vec<i32>,
    pub total: i64,
    pub items: Vec<ProjectListItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTreeLeaf {
    pub project_id: String,
    pub project_name: String,
    pub total_budget: i64,
    pub execution_rate: Option<f64>,
    pub is_fund: bool,
    pub diagnostic_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTreeBureau {
    pub bureau: String,
    pub project_count: i64,
    pub total_budget: i64,
    pub total_execution: i64,
    pub projects: Vec<ProjectTreeLeaf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTreeMinistry {
    pub ministry: String,
    pub project_count: i64,
    pub total_budget: i64,
    pub total_execution: i64,
    pub execution_rate: Option<f64>,
    pub bureaus: Vec<ProjectTreeBureau>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTreeResponse {
    pub fiscal_year: i32,
    pub available_years: Vec<i32>,
    pub total_projects: i64,
    pub total_budget: i64,
    pub total_execution: i64,
    pub ministries: Vec<ProjectTreeMinistry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetail {
    pub fiscal_year: i32,
    pub project_id: String,
    pub ministry: String,
    pub bureau: String,
    pub division: String,
    pub project_name: String,
    pub start_year: Option<i32>,
    pub end_year: Option<i32>,
    pub summary: String,
    pub purpose: String,
    pub current_issue: String,
    pub budget_year: Option<i32>,
    pub initial_budget: i64,
    pub supplementary_budget: i64,
    pub carryover: i64,
    pub reserve_fund: i64,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
    pub next_year_request: i64,
    pub is_fund: bool,
    pub account_category: String,
    pub implementation_method: String,
    pub related_laws: Vec<String>,
    pub policy_tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectYearSummary {
    pub fiscal_year: i32,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
    pub next_year_request: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KpiItem {
    pub id: i64,
    pub fiscal_year: i32,
    pub project_id: String,
    pub kpi_type: String,
    pub indicator_name: String,
    pub unit: String,
    pub target_year: Option<i32>,
    pub target_value: String,
    pub actual_value: String,
    pub achievement_rate: Option<f64>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenditureItem {
    pub id: i64,
    pub fiscal_year: i32,
    pub project_id: String,
    pub block_id: String,
    pub block_name: String,
    pub recipient_name: String,
    pub corporate_number: String,
    pub location: String,
    pub amount: i64,
    pub block_total_amount: i64,
    pub contract_method: String,
    pub bidder_count: Option<i32>,
    pub is_single_bid: bool,
    pub expense_category: String,
    pub purpose: String,
    pub is_other_recipient: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenditureSummary {
    pub total_amount: i64,
    pub recipient_count: i64,
    pub block_count: i64,
    pub single_bid_count: i64,
    pub single_bid_amount: i64,
    pub single_bid_ratio: Option<f64>,
    pub max_subcontract_depth: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelatedSpeechRef {
    pub speech_id: String,
    pub issue_id: String,
    pub session_number: i32,
    pub house: String,
    pub meeting_name: String,
    pub meeting_date: String,
    pub speaker: String,
    pub speaker_group: String,
    pub speaker_position: String,
    pub ref_label: String,
    pub snippet: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticItem {
    pub id: String,
    pub rule_code: String,
    pub rule_label: String,
    pub severity: String,
    pub target_type: String,
    pub target_id: String,
    pub fiscal_year: i32,
    pub ministry: String,
    pub project_name: String,
    pub title: String,
    pub detail: String,
    pub metrics: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDetailResponse {
    pub project: ProjectDetail,
    pub available_years: Vec<ProjectYearSummary>,
    pub kpis: Vec<KpiItem>,
    pub expenditures: Vec<ExpenditureItem>,
    pub expenditure_summary: ExpenditureSummary,
    pub related_speeches: Vec<RelatedSpeechRef>,
    pub diagnostics: Vec<DiagnosticItem>,
}

// Money Call Graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphApiRecipient {
    pub recipient_name: String,
    pub corporate_number: String,
    pub amount: i64,
    pub contract_method: String,
    pub is_single_bid: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphApiNode {
    pub id: String,
    pub kind: String, // "ministry" | "project" | "block"
    pub label: String,
    pub block_id: Option<String>,
    pub corporate_number: Option<String>,
    pub depth: i32,
    pub amount: i64,
    pub recipient_count: i64,
    pub single_bid_ratio: Option<f64>,
    pub contract_method: Option<String>,
    pub top_recipients: Vec<MoneyGraphApiRecipient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphApiEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub amount: i64,
    pub flow_type: String,
    pub is_subcontract: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MoneyGraphResponse {
    pub project_id: String,
    pub fiscal_year: i32,
    pub project_name: String,
    pub ministry: String,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub max_depth: i32,
    pub nodes: Vec<MoneyGraphApiNode>,
    pub edges: Vec<MoneyGraphApiEdge>,
}

// Project Year-over-Year Diff
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDiffSnapshot {
    pub fiscal_year: i32,
    pub project_name: String,
    pub total_budget: i64,
    pub execution_amount: i64,
    pub execution_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NumericDelta {
    pub from: i64,
    pub to: i64,
    pub delta: i64,
    pub delta_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetDiffBlock {
    pub initial_budget: NumericDelta,
    pub supplementary_budget: NumericDelta,
    pub carryover: NumericDelta,
    pub total_budget: NumericDelta,
    pub execution_amount: NumericDelta,
    pub next_year_request: NumericDelta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextDiffHunk {
    pub op: String, // "equal" | "delete" | "insert"
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextFieldDiff {
    pub changed: bool,
    pub from: String,
    pub to: String,
    pub hunks: Vec<TextDiffHunk>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectTextDiffs {
    pub project_name: TextFieldDiff,
    pub summary: TextFieldDiff,
    pub purpose: TextFieldDiff,
    pub current_issue: TextFieldDiff,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KpiDiffEntry {
    pub indicator_name: String,
    pub kpi_type: String,
    pub unit: String,
    pub target_value: String,
    pub actual_value: String,
    pub achievement_rate: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KpiDiffModified {
    pub indicator_name: String,
    pub from_target: String,
    pub to_target: String,
    pub from_actual: String,
    pub to_actual: String,
    pub from_achievement_rate: Option<f64>,
    pub to_achievement_rate: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KpiDiffs {
    pub added: Vec<KpiDiffEntry>,
    pub removed: Vec<KpiDiffEntry>,
    pub modified: Vec<KpiDiffModified>,
    pub unchanged: Vec<KpiDiffEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientDiffEntry {
    pub corporate_number: String,
    pub recipient_name: String,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientDiffChanged {
    pub corporate_number: String,
    pub recipient_name: String,
    pub from_amount: i64,
    pub to_amount: i64,
    pub delta: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecipientDiffs {
    pub added: Vec<RecipientDiffEntry>,
    pub removed: Vec<RecipientDiffEntry>,
    pub changed: Vec<RecipientDiffChanged>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectDiffResponse {
    pub project_id: String,
    pub from_year: i32,
    pub to_year: i32,
    pub available_years: Vec<i32>,
    pub from_project: ProjectDiffSnapshot,
    pub to_project: ProjectDiffSnapshot,
    pub budget_diff: BudgetDiffBlock,
    pub text_diffs: ProjectTextDiffs,
    pub kpi_diffs: KpiDiffs,
    pub recipient_diffs: RecipientDiffs,
}

// ===========================================================================
// 4. Recipients (Find All References)
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientListItem {
    pub corporate_number: String,
    pub recipient_name: String,
    pub location: String,
    pub total_amount: i64,
    pub project_count: i64,
    pub ministry_count: i64,
    pub ministries: Vec<String>,
    pub single_bid_amount: i64,
    pub single_bid_ratio: Option<f64>,
    pub fiscal_years: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientListResponse {
    pub fiscal_year: Option<i32>,
    pub total: i64,
    pub items: Vec<RecipientListItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractMethodBreakdown {
    pub method: String,
    pub count: i64,
    pub amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientSummary {
    pub total_amount: i64,
    pub project_count: i64,
    pub ministry_count: i64,
    pub record_count: i64,
    pub single_bid_count: i64,
    pub single_bid_amount: i64,
    pub single_bid_ratio: Option<f64>,
    pub contract_methods: Vec<ContractMethodBreakdown>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientYearBreakdown {
    pub fiscal_year: i32,
    pub total_amount: i64,
    pub project_count: i64,
    pub ministry_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientMinistryBreakdown {
    pub ministry: String,
    pub total_amount: i64,
    pub project_count: i64,
    pub single_bid_amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientReferenceItem {
    pub fiscal_year: i32,
    pub project_id: String,
    pub project_name: String,
    pub ministry: String,
    pub bureau: String,
    pub block_id: String,
    pub block_name: String,
    pub amount: i64,
    pub contract_method: String,
    pub bidder_count: Option<i32>,
    pub is_single_bid: bool,
    pub expense_category: String,
    pub purpose: String,
    pub subcontract_depth: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipientDetailResponse {
    pub corporate_number: String,
    pub recipient_name: String,
    pub aliases: Vec<String>,
    pub location: String,
    pub summary: RecipientSummary,
    pub by_fiscal_year: Vec<RecipientYearBreakdown>,
    pub by_ministry: Vec<RecipientMinistryBreakdown>,
    pub references: Vec<RecipientReferenceItem>,
    pub related_speeches: Vec<RelatedSpeechRef>,
    pub diagnostics: Vec<DiagnosticItem>,
}

// ===========================================================================
// 5. Diet Speeches & Meetings
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingFacet {
    pub meeting_name: String,
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeakerGroupFacet {
    pub speaker_group: String,
    pub count: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SpeechFacets {
    pub sessions: Vec<i32>,
    pub houses: Vec<String>,
    pub meetings: Vec<MeetingFacet>,
    pub speaker_groups: Vec<SpeakerGroupFacet>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechListItem {
    pub speech_id: String,
    pub issue_id: String,
    pub session_number: i32,
    pub house: String,
    pub meeting_name: String,
    pub meeting_date: String,
    pub speech_order: i32,
    pub speaker: String,
    pub speaker_group: String,
    pub speaker_position: String,
    pub speaker_role: String,
    pub snippet_html: String,
    pub speech_url: String,
    pub ref_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechListResponse {
    pub total: i64,
    pub facets: SpeechFacets,
    pub items: Vec<SpeechListItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechDetail {
    pub speech_id: String,
    pub issue_id: String,
    pub session_number: i32,
    pub house: String,
    pub meeting_name: String,
    pub meeting_date: String,
    pub speech_order: i32,
    pub speaker: String,
    pub speaker_yomi: String,
    pub speaker_group: String,
    pub speaker_position: String,
    pub speaker_role: String,
    pub speech_text: String,
    pub speech_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingSummary {
    pub issue_id: String,
    pub session_number: i32,
    pub house: String,
    pub meeting_name: String,
    pub issue_number: String,
    pub meeting_date: String,
    pub closing: bool,
    pub speech_count: i32,
    pub meeting_url: String,
    pub pdf_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechEntityHighlight {
    pub start_char: usize,
    pub end_char: usize,
    pub kind: String, // "project" | "recipient" | "amount" | "statute" | "past_answer"
    pub matched_text: String,
    pub normalized_value: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub fiscal_year: Option<i32>,
    pub preview_title: String,
    pub preview_summary: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossRefItem {
    pub target_type: String,
    pub target_id: String,
    pub fiscal_year: Option<i32>,
    pub ref_label: String,
    pub snippet: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechDetailResponse {
    pub speech: SpeechDetail,
    pub meeting: Option<MeetingSummary>,
    pub prev_speech_id: Option<String>,
    pub next_speech_id: Option<String>,
    pub entities: Vec<SpeechEntityHighlight>,
    pub references: Vec<CrossRefItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingListResponse {
    pub total: i64,
    pub items: Vec<MeetingSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingSpeechItem {
    pub speech_id: String,
    pub speech_order: i32,
    pub speaker: String,
    pub speaker_group: String,
    pub speaker_position: String,
    pub speaker_role: String,
    pub excerpt: String,
    pub speech_length: i64,
    pub ref_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingRelatedProject {
    pub target_type: String,
    pub target_id: String,
    pub fiscal_year: Option<i32>,
    pub ref_label: String,
    pub mention_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingDetailResponse {
    pub meeting: MeetingSummary,
    pub speeches: Vec<MeetingSpeechItem>,
    pub related_projects: Vec<MeetingRelatedProject>,
}

// ===========================================================================
// 6. Diet Questions & Answers (質問主意書・答弁書)
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionListItem {
    pub question_id: String,
    pub session_number: i32,
    pub house: String,
    pub question_number: i32,
    pub title: String,
    pub submitter: String,
    pub submitter_group: String,
    pub submitted_date: String,
    pub answered_date: String,
    pub has_answer: bool,
    pub snippet_html: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionListResponse {
    pub total: i64,
    pub sessions: Vec<i32>,
    pub items: Vec<QuestionListItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionDetail {
    pub question_id: String,
    pub session_number: i32,
    pub house: String,
    pub question_number: i32,
    pub title: String,
    pub submitter: String,
    pub submitter_group: String,
    pub submitted_date: String,
    pub answered_date: String,
    pub question_text: String,
    pub answer_text: String,
    pub source_url: String,
    pub answer_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionDetailResponse {
    pub question: QuestionDetail,
    pub entities: Vec<SpeechEntityHighlight>,
    pub related_projects: Vec<CrossRefItem>,
    pub related_speeches: Vec<RelatedSpeechRef>,
}

// ===========================================================================
// 7. MOF Budgets (財務省予算書)
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetMinistrySummary {
    pub ministry: String,
    pub item_count: i64,
    pub amount: i64,
    pub prev_amount: i64,
    pub diff_amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetItem {
    pub id: i64,
    pub fiscal_year: i32,
    pub budget_type: String,
    pub account_type: String,
    pub account_name: String,
    pub ministry: String,
    pub organization: String,
    pub item_code: String,
    pub item_name: String,
    pub subitem_name: String,
    pub amount: i64,
    pub prev_amount: i64,
    pub diff_amount: i64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BudgetListResponse {
    pub fiscal_year: Option<i32>,
    pub available_years: Vec<i32>,
    pub budget_types: Vec<String>,
    pub account_types: Vec<String>,
    pub total: i64,
    pub total_amount: i64,
    pub total_prev_amount: i64,
    pub ministries: Vec<BudgetMinistrySummary>,
    pub items: Vec<BudgetItem>,
}

// ===========================================================================
// 8. Diagnostics (Problem Panel)
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsListResponse {
    pub total: i64,
    pub counts_by_severity: BTreeMap<String, i64>,
    pub counts_by_rule: BTreeMap<String, i64>,
    pub items: Vec<DiagnosticItem>,
}

// ===========================================================================
// 9. Analytics Overview
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsSummary {
    pub total_projects: i64,
    pub total_budget: i64,
    pub total_execution: i64,
    pub overall_execution_rate: Option<f64>,
    pub total_expenditure_records: i64,
    pub total_speeches: i64,
    pub total_diagnostics: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MinistryBudgetSummary {
    pub ministry: String,
    pub project_count: i64,
    pub total_budget: i64,
    pub total_execution: i64,
    pub execution_rate: Option<f64>,
    pub carryover: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopRecipientSummary {
    pub corporate_number: String,
    pub recipient_name: String,
    pub total_amount: i64,
    pub project_count: i64,
    pub ministry_count: i64,
    pub single_bid_ratio: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubcontractDepthBucket {
    pub depth: i32,
    pub project_count: i64,
    pub total_amount: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeepestSubcontractProject {
    pub fiscal_year: i32,
    pub project_id: String,
    pub project_name: String,
    pub ministry: String,
    pub max_depth: i32,
    pub total_budget: i64,
    pub block_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechMonthTrend {
    pub month: String,
    pub speech_count: i64,
    pub meeting_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeechCommitteeSummary {
    pub meeting_name: String,
    pub house: String,
    pub speech_count: i64,
    pub meeting_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticBreakdownItem {
    pub rule_code: String,
    pub rule_label: String,
    pub error_count: i64,
    pub warning_count: i64,
    pub info_count: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyticsOverviewResponse {
    pub fiscal_year: i32,
    pub available_years: Vec<i32>,
    pub summary: AnalyticsSummary,
    pub ministry_budgets: Vec<MinistryBudgetSummary>,
    pub top_recipients: Vec<TopRecipientSummary>,
    pub subcontract_depth_distribution: Vec<SubcontractDepthBucket>,
    pub deepest_subcontract_projects: Vec<DeepestSubcontractProject>,
    pub speech_trends_by_month: Vec<SpeechMonthTrend>,
    pub speech_by_committee: Vec<SpeechCommitteeSummary>,
    pub diagnostic_breakdown: Vec<DiagnosticBreakdownItem>,
}

// ===========================================================================
// 10. Workspace, Annotations, Activity History & Preferences
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceProject {
    pub id: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub archived: bool,
    pub pinned: bool,
    pub annotation_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceProjectListResponse {
    pub projects: Vec<WorkspaceProject>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceProjectResponse {
    pub project: WorkspaceProject,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceProjectCreateRequest {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_project_color")]
    pub color: String,
}

fn default_project_color() -> String {
    "sky".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceProjectUpdateRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub color: Option<String>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteResponse {
    pub deleted: bool,
    pub id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceAnnotation {
    pub id: String,
    pub workspace_project_id: String,
    pub target_type: String,
    pub target_id: String,
    pub fiscal_year: Option<i32>,
    pub target_title: String,
    pub anchor_line: i32,
    pub quote_text: String,
    pub memo: String,
    pub color: String,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceAnnotationListResponse {
    pub annotations: Vec<WorkspaceAnnotation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceAnnotationResponse {
    pub annotation: WorkspaceAnnotation,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceAnnotationCreateRequest {
    #[serde(default = "default_workspace_project_id")]
    pub workspace_project_id: String,
    pub target_type: String,
    pub target_id: String,
    pub fiscal_year: Option<i32>,
    #[serde(default)]
    pub target_title: String,
    #[serde(default = "default_anchor_line")]
    pub anchor_line: i32,
    #[serde(default)]
    pub quote_text: String,
    #[serde(default)]
    pub memo: String,
    #[serde(default = "default_annotation_color")]
    pub color: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

fn default_workspace_project_id() -> String {
    "default".to_string()
}

fn default_anchor_line() -> i32 {
    1
}

fn default_annotation_color() -> String {
    "amber".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkspaceAnnotationUpdateRequest {
    pub memo: Option<String>,
    pub color: Option<String>,
    pub tags: Option<Vec<String>>,
    pub workspace_project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityHistoryItem {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub query_text: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub fiscal_year: Option<i32>,
    pub metadata: Value,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityHistoryListResponse {
    pub items: Vec<ActivityHistoryItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityHistoryItemResponse {
    pub item: ActivityHistoryItem,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ActivityHistoryCreateRequest {
    pub kind: String,
    #[serde(default)]
    pub title: String,
    pub query_text: Option<String>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub fiscal_year: Option<i32>,
    #[serde(default = "default_json_obj")]
    pub metadata: Value,
}

fn default_json_obj() -> Value {
    Value::Object(Default::default())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearHistoryResponse {
    pub cleared: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreferencesResponse {
    pub prefs: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PreferencesUpdateRequest {
    pub prefs: Value,
}

// ===========================================================================
// 11. AI RAG Assistant & Draft Consistency Checker
// ===========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderInfo {
    pub id: String,
    pub label: String,
    pub configured: bool,
    pub requires_key: bool,
    pub default_model: String,
    pub base_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiStatusResponse {
    pub active_provider: String,
    pub active_model: String,
    pub local_rag_available: bool,
    pub providers: Vec<AiProviderInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSettingsResponse {
    pub active_provider: String,
    pub active_model: String,
    pub base_url: String,
    pub temperature: f64,
    pub thinking_mode: String,
    pub configured_providers: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AiSettingsUpdateRequest {
    pub active_provider: Option<String>,
    pub active_model: Option<String>,
    pub base_url: Option<String>,
    pub temperature: Option<f64>,
    pub thinking_mode: Option<String>,
    pub api_key_provider: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSessionSummary {
    pub id: String,
    pub workspace_project_id: Option<String>,
    pub title: String,
    pub context_type: String,
    pub context_id: Option<String>,
    pub fiscal_year: Option<i32>,
    pub archived: bool,
    pub pinned: bool,
    pub message_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSessionListResponse {
    pub sessions: Vec<AiSessionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSessionResponse {
    pub session: AiSessionSummary,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AiSessionCreateRequest {
    pub title: Option<String>,
    pub context_type: Option<String>,
    pub context_id: Option<String>,
    pub fiscal_year: Option<i32>,
    pub workspace_project_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct AiSessionUpdateRequest {
    pub title: Option<String>,
    pub pinned: Option<bool>,
    pub archived: Option<bool>,
    pub workspace_project_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiCitation {
    pub kind: String, // "project" | "speech" | "recipient" | "question" | "budget" | "diagnostic"
    pub id: String,
    pub fiscal_year: Option<i32>,
    pub title: String,
    pub subtitle: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiThinkingStep {
    pub step: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiMessage {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub action: Option<String>,
    pub content: String,
    pub thinking_text: Option<String>,
    pub thinking_steps: Vec<AiThinkingStep>,
    pub citations: Vec<AiCitation>,
    pub provider_used: Option<String>,
    pub model_used: Option<String>,
    pub fallback_notice: Option<String>,
    pub latency_ms: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiSessionDetailResponse {
    pub session: AiSessionSummary,
    pub messages: Vec<AiMessage>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AiChatRequest {
    pub session_id: Option<String>,
    pub message: String,
    #[serde(default = "default_ai_action")]
    pub action: String,
    #[serde(default = "default_context_type")]
    pub context_type: String,
    pub context_id: Option<String>,
    pub fiscal_year: Option<i32>,
    pub workspace_project_id: Option<String>,
    pub thinking_mode: Option<String>,
    #[serde(default = "default_true")]
    pub stream: bool,
}

fn default_ai_action() -> String {
    "chat".to_string()
}

fn default_context_type() -> String {
    "general".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChatSyncResponse {
    pub session_id: String,
    pub message: AiMessage,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DraftCheckRequest {
    pub draft_text: String,
    #[serde(default = "default_draft_title")]
    pub title: String,
    pub fiscal_year: Option<i32>,
}

fn default_draft_title() -> String {
    "答弁・政策ドラフト".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedAmountItem {
    pub text: String,
    pub yen: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftCheckFinding {
    pub severity: String, // "error" | "warning" | "info"
    pub category: String,
    pub title: String,
    pub detail: String,
    pub citation: Option<AiCitation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftCheckResponse {
    pub summary: String,
    pub risk_level: String, // "high" | "medium" | "low"
    pub extracted_amounts: Vec<ExtractedAmountItem>,
    pub extracted_laws: Vec<String>,
    pub findings: Vec<DraftCheckFinding>,
    pub related_projects: Vec<SearchProjectHit>,
    pub related_speeches: Vec<SearchSpeechHit>,
    pub related_diagnostics: Vec<DiagnosticItem>,
    pub latency_ms: u64,
}
