export type ThemeMode = 'dark' | 'light';

export type ActivityTab =
  | 'projects'
  | 'diet'
  | 'questions'
  | 'recipients'
  | 'budgets'
  | 'search'
  | 'analytics'
  | 'workspace'
  | 'history';

export type WorkbenchMode = 'editor' | 'analytics';

export type SearchScope = 'all' | 'projects' | 'speeches' | 'recipients' | 'questions' | 'budgets';

export type ProjectSubMode = 'overview' | 'graph' | 'diff';

export type DiagnosticSeverity = 'error' | 'warning' | 'info' | string;

export type DiagnosticRuleCode =
  | 'DEEP_SUBCONTRACT'
  | 'SINGLE_BID_HIGH'
  | 'LOW_EXECUTION'
  | 'KPI_DRIFT'
  | 'POLICY_OVERLAP'
  | string;

export type AiProviderId = 'local' | 'ollama' | 'openai' | 'gemini' | 'anthropic' | string;
export type ThinkingMode = 'fast' | 'balanced' | 'deep' | string;

// ---------------------------------------------------------------------------
// 1. System & Stats
// ---------------------------------------------------------------------------
export interface HealthResponse {
  status: string;
  service: string;
  version: string;
  database: {
    connected: boolean;
    pgroonga: boolean;
    pgroonga_version?: string;
  };
  timestamp: string;
}

export interface StatsResponse {
  counts: {
    rs_projects: number;
    rs_projects_distinct: number;
    rs_expenditures: number;
    rs_expenditure_links: number;
    rs_kpis: number;
    mof_budgets: number;
    diet_meetings: number;
    diet_speeches: number;
    diet_questions: number;
    cross_references: number;
    diagnostics: number;
  };
  fiscal_years: number[];
  latest_fiscal_year: number | null;
  diet_sessions: number[];
  houses: string[];
  ministries: string[];
  diagnostics_by_severity: Record<string, number>;
  diagnostics_by_rule: Record<string, number>;
  meta: Record<string, string>;
}

// ---------------------------------------------------------------------------
// 2. Unified PGroonga Search
// ---------------------------------------------------------------------------
export interface SearchProjectHit {
  fiscal_year: number;
  project_id: string;
  ministry: string;
  bureau: string;
  project_name: string;
  total_budget: number;
  execution_amount: number;
  execution_rate: number | null;
  is_fund: boolean;
  snippet_html: string;
  score: number;
}

export interface SearchSpeechHit {
  speech_id: string;
  issue_id: string;
  session_number: number;
  house: string;
  meeting_name: string;
  meeting_date: string;
  speaker: string;
  speaker_group: string;
  speaker_position: string;
  snippet_html: string;
  score: number;
}

export interface SearchRecipientHit {
  corporate_number: string;
  recipient_name: string;
  total_amount: number;
  project_count: number;
  ministry_count: number;
  ministries: string[];
  single_bid_ratio: number | null;
  snippet_html: string;
  score: number;
}

export interface SearchQuestionHit {
  question_id: string;
  session_number: number;
  house: string;
  question_number: number;
  title: string;
  submitter: string;
  submitted_date: string;
  answered_date: string;
  snippet_html: string;
  score: number;
}

export interface SearchBudgetHit {
  id: number;
  fiscal_year: number;
  budget_type: string;
  account_type: string;
  ministry: string;
  organization: string;
  item_name: string;
  subitem_name: string;
  amount: number;
  prev_amount: number;
  diff_amount: number;
  snippet_html: string;
  score: number;
}

export interface SearchResponse {
  query: string;
  scope: SearchScope;
  latency_ms: number;
  total: number;
  totals: {
    projects: number;
    speeches: number;
    recipients: number;
    questions: number;
    budgets: number;
  };
  results: {
    projects: SearchProjectHit[];
    speeches: SearchSpeechHit[];
    recipients: SearchRecipientHit[];
    questions: SearchQuestionHit[];
    budgets: SearchBudgetHit[];
  };
}

// ---------------------------------------------------------------------------
// 3. RS Projects, Tree, Detail, Money Call Graph & Diff
// ---------------------------------------------------------------------------
export interface ProjectSummaryItem {
  fiscal_year: number;
  project_id: string;
  ministry: string;
  bureau: string;
  division: string;
  project_name: string;
  initial_budget: number;
  supplementary_budget: number;
  carryover: number;
  total_budget: number;
  execution_amount: number;
  execution_rate: number | null;
  next_year_request: number;
  is_fund: boolean;
  diagnostic_count: number;
}

export interface ProjectsListResponse {
  fiscal_year: number | null;
  available_years: number[];
  total: number;
  items: ProjectSummaryItem[];
}

export interface ProjectTreeLeaf {
  project_id: string;
  project_name: string;
  total_budget: number;
  execution_rate: number | null;
  is_fund: boolean;
  diagnostic_count: number;
}

export interface ProjectTreeBureau {
  bureau: string;
  project_count: number;
  total_budget: number;
  total_execution: number;
  projects: ProjectTreeLeaf[];
}

export interface ProjectTreeMinistry {
  ministry: string;
  project_count: number;
  total_budget: number;
  total_execution: number;
  execution_rate: number | null;
  bureaus: ProjectTreeBureau[];
}

export interface ProjectTreeResponse {
  fiscal_year: number | null;
  available_years: number[];
  total_projects: number;
  total_budget: number;
  total_execution: number;
  ministries: ProjectTreeMinistry[];
}

export interface ProjectDetailRecord {
  fiscal_year: number;
  project_id: string;
  ministry: string;
  bureau: string;
  division: string;
  project_name: string;
  start_year: number | null;
  end_year: number | null;
  summary: string;
  purpose: string;
  current_issue: string;
  budget_year: number | null;
  initial_budget: number;
  supplementary_budget: number;
  carryover: number;
  reserve_fund: number;
  total_budget: number;
  execution_amount: number;
  execution_rate: number | null;
  next_year_request: number;
  is_fund: boolean;
  account_category: string;
  implementation_method: string;
  related_laws: string[];
  policy_tags: string[];
}

export interface ProjectYearSnapshot {
  fiscal_year: number;
  total_budget: number;
  execution_amount: number;
  execution_rate: number | null;
  next_year_request: number;
}

export interface ProjectKpi {
  id: number;
  fiscal_year: number;
  project_id: string;
  kpi_type: string;
  indicator_name: string;
  unit: string;
  target_year: number | null;
  target_value: string;
  actual_value: string;
  achievement_rate: number | null;
  note: string;
}

export interface ProjectExpenditure {
  id: number;
  fiscal_year: number;
  project_id: string;
  block_id: string;
  block_name: string;
  recipient_name: string;
  corporate_number: string;
  location: string;
  amount: number;
  block_total_amount: number;
  contract_method: string;
  bidder_count: number | null;
  is_single_bid: boolean;
  expense_category: string;
  purpose: string;
  is_other_recipient: boolean;
}

export interface ProjectExpenditureSummary {
  total_amount: number;
  recipient_count: number;
  block_count: number;
  single_bid_count: number;
  single_bid_amount: number;
  single_bid_ratio: number | null;
  max_subcontract_depth: number;
}

export interface RelatedSpeechRef {
  speech_id: string;
  issue_id: string;
  session_number: number;
  house: string;
  meeting_name: string;
  meeting_date: string;
  speaker: string;
  speaker_group: string;
  speaker_position: string;
  ref_label: string;
  snippet: string;
  confidence: number;
}

export interface DiagnosticItem {
  id: string;
  rule_code: DiagnosticRuleCode;
  rule_label: string;
  severity: DiagnosticSeverity;
  target_type: string;
  target_id: string;
  fiscal_year: number;
  ministry: string;
  project_name: string;
  title: string;
  detail: string;
  metrics: Record<string, unknown>;
}

export interface ProjectDetailResponse {
  project: ProjectDetailRecord;
  available_years: ProjectYearSnapshot[];
  kpis: ProjectKpi[];
  expenditures: ProjectExpenditure[];
  expenditure_summary: ProjectExpenditureSummary;
  related_speeches: RelatedSpeechRef[];
  diagnostics: DiagnosticItem[];
}

export interface MoneyGraphTopRecipient {
  recipient_name: string;
  corporate_number: string;
  amount: number;
  contract_method: string;
  is_single_bid: boolean;
}

export interface MoneyGraphNode {
  id: string;
  kind: 'ministry' | 'project' | 'block' | string;
  label: string;
  block_id: string | null;
  corporate_number: string | null;
  depth: number;
  amount: number;
  recipient_count: number;
  single_bid_ratio: number | null;
  contract_method: string | null;
  top_recipients: MoneyGraphTopRecipient[];
}

export interface MoneyGraphEdge {
  id: string;
  source: string;
  target: string;
  amount: number;
  flow_type: string;
  is_subcontract: boolean;
}

export interface MoneyGraphResponse {
  project_id: string;
  fiscal_year: number;
  project_name: string;
  ministry: string;
  total_budget: number;
  execution_amount: number;
  max_depth: number;
  nodes: MoneyGraphNode[];
  edges: MoneyGraphEdge[];
}

export interface NumericDiffEntry {
  from: number;
  to: number;
  delta: number;
  delta_pct: number | null;
}

export interface TextDiffHunk {
  op: 'equal' | 'delete' | 'insert';
  text: string;
}

export interface TextDiffField {
  changed: boolean;
  from: string;
  to: string;
  hunks: TextDiffHunk[];
}

export interface ProjectDiffResponse {
  project_id: string;
  from_year: number;
  to_year: number;
  available_years: number[];
  from_project: {
    fiscal_year: number;
    project_name: string;
    total_budget: number;
    execution_amount: number;
    execution_rate: number | null;
  } | null;
  to_project: {
    fiscal_year: number;
    project_name: string;
    total_budget: number;
    execution_amount: number;
    execution_rate: number | null;
  } | null;
  budget_diff: {
    initial_budget: NumericDiffEntry;
    supplementary_budget: NumericDiffEntry;
    carryover: NumericDiffEntry;
    total_budget: NumericDiffEntry;
    execution_amount: NumericDiffEntry;
    next_year_request: NumericDiffEntry;
  };
  text_diffs: {
    project_name: TextDiffField;
    summary: TextDiffField;
    purpose: TextDiffField;
    current_issue: TextDiffField;
  };
  kpi_diffs: {
    added: Array<Record<string, unknown>>;
    removed: Array<Record<string, unknown>>;
    modified: Array<{
      indicator_name: string;
      from_target: string;
      to_target: string;
      from_actual: string;
      to_actual: string;
      from_achievement_rate: number | null;
      to_achievement_rate: number | null;
    }>;
    unchanged: Array<Record<string, unknown>>;
  };
  recipient_diffs: {
    added: Array<{
      corporate_number: string;
      recipient_name: string;
      amount: number;
    }>;
    removed: Array<{
      corporate_number: string;
      recipient_name: string;
      amount: number;
    }>;
    changed: Array<{
      corporate_number: string;
      recipient_name: string;
      from_amount: number;
      to_amount: number;
      delta: number;
    }>;
  };
}

// ---------------------------------------------------------------------------
// 4. Recipients (Find All References)
// ---------------------------------------------------------------------------
export interface RecipientSummaryItem {
  corporate_number: string;
  recipient_name: string;
  location: string;
  total_amount: number;
  project_count: number;
  ministry_count: number;
  ministries: string[];
  single_bid_amount: number;
  single_bid_ratio: number | null;
  fiscal_years: number[];
}

export interface RecipientsListResponse {
  fiscal_year: number | null;
  total: number;
  items: RecipientSummaryItem[];
}

export interface RecipientReferenceItem {
  fiscal_year: number;
  project_id: string;
  project_name: string;
  ministry: string;
  bureau: string;
  block_id: string;
  block_name: string;
  amount: number;
  contract_method: string;
  bidder_count: number | null;
  is_single_bid: boolean;
  expense_category: string;
  purpose: string;
  subcontract_depth: number;
}

export interface RecipientDetailResponse {
  corporate_number: string;
  recipient_name: string;
  aliases: string[];
  location: string;
  summary: {
    total_amount: number;
    project_count: number;
    ministry_count: number;
    record_count: number;
    single_bid_count: number;
    single_bid_amount: number;
    single_bid_ratio: number | null;
    contract_methods: Array<{
      method: string;
      count: number;
      amount: number;
    }>;
  };
  by_fiscal_year: Array<{
    fiscal_year: number;
    total_amount: number;
    project_count: number;
    ministry_count: number;
  }>;
  by_ministry: Array<{
    ministry: string;
    total_amount: number;
    project_count: number;
    single_bid_amount: number;
  }>;
  references: RecipientReferenceItem[];
  related_speeches: RelatedSpeechRef[];
  diagnostics: DiagnosticItem[];
}

// ---------------------------------------------------------------------------
// 5. Diet Speeches & Meetings
// ---------------------------------------------------------------------------
export interface SpeechListItem {
  speech_id: string;
  issue_id: string;
  session_number: number;
  house: string;
  meeting_name: string;
  meeting_date: string;
  speech_order: number;
  speaker: string;
  speaker_group: string;
  speaker_position: string;
  speaker_role: string;
  snippet_html: string;
  speech_url: string;
  ref_count: number;
}

export interface SpeechesListResponse {
  total: number;
  facets: {
    sessions: number[];
    houses: string[];
    meetings: Array<{ meeting_name: string; count: number }>;
    speaker_groups: Array<{ speaker_group: string; count: number }>;
  };
  items: SpeechListItem[];
}

export interface ExtractedEntity {
  start_char: number;
  end_char: number;
  kind: 'project' | 'amount' | 'law' | 'recipient' | 'answer' | string;
  matched_text: string;
  normalized_value: string;
  target_type: string | null;
  target_id: string | null;
  fiscal_year: number | null;
  preview_title: string;
  preview_summary: string;
  confidence: number;
}

export interface SpeechReferenceItem {
  target_type: string;
  target_id: string;
  fiscal_year: number | null;
  ref_label: string;
  snippet: string;
  confidence: number;
}

export interface MeetingRecord {
  issue_id: string;
  session_number: number;
  house: string;
  meeting_name: string;
  issue_number: string;
  meeting_date: string;
  closing?: boolean;
  speech_count: number;
  meeting_url: string;
  pdf_url: string;
}

export interface SpeechDetailResponse {
  speech: {
    speech_id: string;
    issue_id: string;
    session_number: number;
    house: string;
    meeting_name: string;
    meeting_date: string;
    speech_order: number;
    speaker: string;
    speaker_yomi: string;
    speaker_group: string;
    speaker_position: string;
    speaker_role: string;
    speech_text: string;
    speech_url: string;
  };
  meeting: MeetingRecord | null;
  prev_speech_id: string | null;
  next_speech_id: string | null;
  entities: ExtractedEntity[];
  references: SpeechReferenceItem[];
}

export interface MeetingsListResponse {
  total: number;
  items: MeetingRecord[];
}

export interface MeetingDetailResponse {
  meeting: MeetingRecord;
  speeches: Array<{
    speech_id: string;
    speech_order: number;
    speaker: string;
    speaker_group: string;
    speaker_position: string;
    speaker_role: string;
    excerpt: string;
    speech_length: number;
    ref_count: number;
  }>;
  related_projects: Array<{
    target_type: string;
    target_id: string;
    fiscal_year: number | null;
    ref_label: string;
    mention_count: number;
  }>;
}

// ---------------------------------------------------------------------------
// 6. Diet Questions & Cabinet Answers
// ---------------------------------------------------------------------------
export interface QuestionListItem {
  question_id: string;
  session_number: number;
  house: string;
  question_number: number;
  title: string;
  submitter: string;
  submitter_group: string;
  submitted_date: string;
  answered_date: string;
  has_answer: boolean;
  snippet_html: string;
}

export interface QuestionsListResponse {
  total: number;
  sessions: number[];
  items: QuestionListItem[];
}

export interface QuestionDetailResponse {
  question: {
    question_id: string;
    session_number: number;
    house: string;
    question_number: number;
    title: string;
    submitter: string;
    submitter_group: string;
    submitted_date: string;
    answered_date: string;
    question_text: string;
    answer_text: string;
    source_url: string;
    answer_url: string;
  };
  entities: ExtractedEntity[];
  related_projects: SpeechReferenceItem[];
  related_speeches: RelatedSpeechRef[];
}

// ---------------------------------------------------------------------------
// 7. MOF Budgets
// ---------------------------------------------------------------------------
export interface MofBudgetItem {
  id: number;
  fiscal_year: number;
  budget_type: string;
  account_type: string;
  account_name: string;
  ministry: string;
  organization: string;
  item_code: string;
  item_name: string;
  subitem_name: string;
  amount: number;
  prev_amount: number;
  diff_amount: number;
  note: string;
}

export interface MofBudgetsResponse {
  fiscal_year: number | null;
  available_years: number[];
  budget_types: string[];
  account_types: string[];
  total: number;
  total_amount: number;
  total_prev_amount: number;
  ministries: Array<{
    ministry: string;
    item_count: number;
    amount: number;
    prev_amount: number;
    diff_amount: number;
  }>;
  items: MofBudgetItem[];
}

// ---------------------------------------------------------------------------
// 8. Diagnostics (Problem Panel)
// ---------------------------------------------------------------------------
export interface DiagnosticsResponse {
  total: number;
  counts_by_severity: Record<string, number>;
  counts_by_rule: Record<string, number>;
  items: DiagnosticItem[];
}

// ---------------------------------------------------------------------------
// 9. Analytics Overview
// ---------------------------------------------------------------------------
export interface AnalyticsOverviewResponse {
  fiscal_year: number | null;
  available_years: number[];
  summary: {
    total_projects: number;
    total_budget: number;
    total_execution: number;
    overall_execution_rate: number | null;
    total_expenditure_records: number;
    total_speeches: number;
    total_diagnostics: number;
  };
  ministry_budgets: Array<{
    ministry: string;
    project_count: number;
    total_budget: number;
    total_execution: number;
    execution_rate: number | null;
    carryover: number;
  }>;
  top_recipients: Array<{
    corporate_number: string;
    recipient_name: string;
    total_amount: number;
    project_count: number;
    ministry_count: number;
    single_bid_ratio: number | null;
  }>;
  subcontract_depth_distribution: Array<{
    depth: number;
    project_count: number;
    total_amount: number;
  }>;
  deepest_subcontract_projects: Array<{
    fiscal_year: number;
    project_id: string;
    project_name: string;
    ministry: string;
    max_depth: number;
    total_budget: number;
    block_count: number;
  }>;
  speech_trends_by_month: Array<{
    month: string;
    speech_count: number;
    meeting_count: number;
  }>;
  speech_by_committee: Array<{
    meeting_name: string;
    house: string;
    speech_count: number;
    meeting_count: number;
  }>;
  diagnostic_breakdown: Array<{
    rule_code: string;
    rule_label: string;
    error_count: number;
    warning_count: number;
    info_count: number;
    total: number;
  }>;
}

// ---------------------------------------------------------------------------
// 10. Workspace Projects, Annotations, History & Preferences
// ---------------------------------------------------------------------------
export interface WorkspaceProject {
  id: string;
  name: string;
  description: string;
  color: string;
  archived: boolean;
  pinned: boolean;
  annotation_count: number;
  created_at: string;
  updated_at: string;
}

export interface WorkspaceAnnotation {
  id: string;
  workspace_project_id: string;
  target_type: string;
  target_id: string;
  fiscal_year: number | null;
  target_title: string;
  anchor_line: number;
  quote_text: string;
  memo: string;
  color: string;
  tags: string[];
  created_at: string;
  updated_at: string;
}

export interface ActivityHistoryItem {
  id: number;
  kind: string;
  title: string;
  query_text: string | null;
  target_type: string | null;
  target_id: string | null;
  fiscal_year: number | null;
  metadata: Record<string, unknown>;
  created_at: string;
}

export interface UserPreferences {
  theme?: ThemeMode;
  layout_preset?: string;
  font_family?: string;
  font_size?: number;
  line_height?: number;
  default_fiscal_year?: number | null;
  show_entity_highlights?: boolean;
  active_workspace_project_id?: string;
}

// ---------------------------------------------------------------------------
// 11. AI RAG & Draft Checker
// ---------------------------------------------------------------------------
export interface AiProviderInfo {
  id: AiProviderId;
  label: string;
  configured: boolean;
  requires_key: boolean;
  default_model: string;
  base_url: string;
}

export interface AiStatusResponse {
  active_provider: AiProviderId;
  active_model: string;
  local_rag_available: boolean;
  providers: AiProviderInfo[];
}

export interface AiSettingsResponse {
  active_provider: AiProviderId;
  active_model: string;
  base_url: string;
  temperature: number;
  thinking_mode: ThinkingMode;
  configured_providers: string[];
}

export interface AiCitation {
  kind: 'project' | 'speech' | 'recipient' | 'question' | 'budget' | 'diagnostic' | string;
  id: string;
  fiscal_year: number | null;
  title: string;
  subtitle: string;
  snippet: string;
}

export interface AiThinkingStep {
  step: string;
  detail: string;
}

export interface AiSessionSummary {
  id: string;
  workspace_project_id: string | null;
  title: string;
  context_type: string;
  context_id: string | null;
  fiscal_year: number | null;
  archived: boolean;
  pinned: boolean;
  message_count?: number;
  created_at: string;
  updated_at: string;
}

export interface AiMessage {
  id: string;
  session_id: string;
  role: 'user' | 'assistant' | string;
  action: string | null;
  content: string;
  thinking_text: string | null;
  thinking_steps: AiThinkingStep[];
  citations: AiCitation[];
  provider_used: string | null;
  model_used: string | null;
  fallback_notice: string | null;
  latency_ms: number;
  created_at: string;
}

export interface DraftFinding {
  severity: DiagnosticSeverity;
  category: string;
  title: string;
  detail: string;
  citation?: AiCitation | null;
}

export interface DraftCheckResponse {
  summary: string;
  risk_level: 'low' | 'medium' | 'high' | string;
  extracted_amounts: Array<{ text: string; yen: number }>;
  extracted_laws: string[];
  findings: DraftFinding[];
  related_projects: Array<Record<string, unknown>>;
  related_speeches: Array<Record<string, unknown>>;
  related_diagnostics: DiagnosticItem[];
  latency_ms: number;
}

// ---------------------------------------------------------------------------
// IDE Editor Tabs & Navigation Targets
// ---------------------------------------------------------------------------
export type EditorTabKind = 'project' | 'speech' | 'meeting' | 'recipient' | 'question' | 'budgets';

export interface NavTarget {
  kind: EditorTabKind;
  id: string;
  title?: string;
  subtitle?: string;
  fiscalYear?: number | null;
  subMode?: ProjectSubMode;
  highlightBlockId?: string | null;
  budgetMinistry?: string | null;
  budgetQuery?: string | null;
}

export interface EditorTab {
  tabId: string;
  kind: EditorTabKind;
  id: string;
  title: string;
  subtitle?: string;
  fiscalYear?: number | null;
  subMode?: ProjectSubMode;
  highlightBlockId?: string | null;
  budgetMinistry?: string | null;
  budgetQuery?: string | null;
}

export interface PaneState {
  tabs: EditorTab[];
  activeTabId: string | null;
  history: NavTarget[];
  historyIndex: number;
}
