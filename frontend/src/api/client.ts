import type {
  ActivityHistoryItem,
  AiCitation,
  AiMessage,
  AiSessionSummary,
  AiSettingsResponse,
  AiStatusResponse,
  AiThinkingStep,
  AnalyticsOverviewResponse,
  DiagnosticsResponse,
  DraftCheckResponse,
  HealthResponse,
  MeetingDetailResponse,
  MeetingsListResponse,
  MofBudgetsResponse,
  MoneyGraphResponse,
  ProjectDetailResponse,
  ProjectDiffResponse,
  ProjectsListResponse,
  ProjectTreeResponse,
  QuestionDetailResponse,
  QuestionsListResponse,
  RecipientDetailResponse,
  RecipientsListResponse,
  SearchResponse,
  SearchScope,
  SpeechDetailResponse,
  SpeechesListResponse,
  StatsResponse,
  UserPreferences,
  WorkspaceAnnotation,
  WorkspaceProject,
} from '../types/api';

export class ApiError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
  }
}

function buildQuery(params: Record<string, string | number | boolean | null | undefined>): string {
  const qs = new URLSearchParams();
  for (const [k, v] of Object.entries(params)) {
    if (v === undefined || v === null || v === '') continue;
    qs.set(k, String(v));
  }
  const str = qs.toString();
  return str ? `?${str}` : '';
}

async function requestJson<T>(
  path: string,
  options: RequestInit = {}
): Promise<T> {
  const res = await fetch(path, {
    ...options,
    headers: {
      ...(options.body ? { 'Content-Type': 'application/json' } : {}),
      ...(options.headers || {}),
    },
  });

  if (!res.ok) {
    let code = 'HTTP_ERROR';
    let message = `HTTP ${res.status}`;
    try {
      const data = await res.json();
      if (data?.error?.code) code = data.error.code;
      if (data?.error?.message) message = data.error.message;
      else if (typeof data?.message === 'string') message = data.message;
    } catch {
      // ignore non-json error bodies
    }
    throw new ApiError(res.status, code, message);
  }

  return (await res.json()) as T;
}

export interface StreamChatHandlers {
  onMeta?: (data: { session_id?: string; provider?: string; model?: string }) => void;
  onThinking?: (step: AiThinkingStep) => void;
  onCitations?: (citations: AiCitation[]) => void;
  onDelta?: (text: string) => void;
  onDone?: (payload: {
    session_id: string;
    message_id?: string;
    content: string;
    citations: AiCitation[];
    thinking_steps?: AiThinkingStep[];
    provider_used?: string;
    model_used?: string;
    fallback_notice?: string | null;
    latency_ms?: number;
  }) => void;
  onError?: (err: string) => void;
}

export const api = {
  // 1. System & Stats
  getHealth(signal?: AbortSignal) {
    return requestJson<HealthResponse>('/api/health', { signal });
  },

  getStats(signal?: AbortSignal) {
    return requestJson<StatsResponse>('/api/stats', { signal });
  },

  // 2. Unified PGroonga Search
  search(
    params: {
      q: string;
      scope?: SearchScope;
      fiscal_year?: number | null;
      ministry?: string;
      house?: string;
      limit?: number;
      offset?: number;
    },
    signal?: AbortSignal
  ) {
    return requestJson<SearchResponse>(`/api/search${buildQuery(params)}`, { signal });
  },

  // 3. RS Projects
  getProjects(
    params: {
      fiscal_year?: number | null;
      all_years?: boolean;
      ministry?: string;
      bureau?: string;
      is_fund?: boolean;
      q?: string;
      sort?: 'budget_desc' | 'execution_desc' | 'execution_rate_asc' | 'name_asc';
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<ProjectsListResponse>(`/api/projects${buildQuery(params)}`, { signal });
  },

  getProjectsTree(
    params: {
      fiscal_year?: number | null;
      is_fund?: boolean;
      q?: string;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<ProjectTreeResponse>(`/api/projects/tree${buildQuery(params)}`, { signal });
  },

  getProjectDetail(projectId: string, fiscalYear?: number | null, signal?: AbortSignal) {
    const qs = buildQuery({ fiscal_year: fiscalYear ?? undefined });
    return requestJson<ProjectDetailResponse>(
      `/api/projects/${encodeURIComponent(projectId)}${qs}`,
      { signal }
    );
  },

  getProjectMoneyGraph(projectId: string, fiscalYear?: number | null, signal?: AbortSignal) {
    const qs = buildQuery({ fiscal_year: fiscalYear ?? undefined });
    return requestJson<MoneyGraphResponse>(
      `/api/projects/${encodeURIComponent(projectId)}/money-graph${qs}`,
      { signal }
    );
  },

  getProjectDiff(
    projectId: string,
    params: { from_year?: number | null; to_year?: number | null } = {},
    signal?: AbortSignal
  ) {
    return requestJson<ProjectDiffResponse>(
      `/api/projects/${encodeURIComponent(projectId)}/diff${buildQuery(params)}`,
      { signal }
    );
  },

  // 4. Recipients (Find All References)
  getRecipients(
    params: {
      q?: string;
      fiscal_year?: number | null;
      ministry?: string;
      only_single_bid?: boolean;
      sort?: 'amount_desc' | 'projects_desc' | 'single_bid_desc';
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<RecipientsListResponse>(`/api/recipients${buildQuery(params)}`, { signal });
  },

  getRecipientDetail(corporateNumber: string, fiscalYear?: number | null, signal?: AbortSignal) {
    const qs = buildQuery({ fiscal_year: fiscalYear ?? undefined });
    return requestJson<RecipientDetailResponse>(
      `/api/recipients/${encodeURIComponent(corporateNumber)}${qs}`,
      { signal }
    );
  },

  // 5. Diet Speeches & Meetings
  getSpeeches(
    params: {
      session?: number | null;
      house?: string;
      meeting_name?: string;
      speaker?: string;
      speaker_group?: string;
      date_from?: string;
      date_to?: string;
      q?: string;
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<SpeechesListResponse>(`/api/speeches${buildQuery(params)}`, { signal });
  },

  getSpeechDetail(speechId: string, signal?: AbortSignal) {
    return requestJson<SpeechDetailResponse>(
      `/api/speeches/${encodeURIComponent(speechId)}`,
      { signal }
    );
  },

  getMeetings(
    params: {
      session?: number | null;
      house?: string;
      meeting_name?: string;
      date_from?: string;
      date_to?: string;
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<MeetingsListResponse>(`/api/meetings${buildQuery(params)}`, { signal });
  },

  getMeetingDetail(issueId: string, signal?: AbortSignal) {
    return requestJson<MeetingDetailResponse>(
      `/api/meetings/${encodeURIComponent(issueId)}`,
      { signal }
    );
  },

  // 6. Diet Questions & Answers
  getQuestions(
    params: {
      session?: number | null;
      house?: string;
      submitter?: string;
      q?: string;
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<QuestionsListResponse>(`/api/questions${buildQuery(params)}`, { signal });
  },

  getQuestionDetail(questionId: string, signal?: AbortSignal) {
    return requestJson<QuestionDetailResponse>(
      `/api/questions/${encodeURIComponent(questionId)}`,
      { signal }
    );
  },

  // 7. MOF Budgets
  getBudgets(
    params: {
      fiscal_year?: number | null;
      budget_type?: string;
      account_type?: string;
      ministry?: string;
      q?: string;
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<MofBudgetsResponse>(`/api/budgets${buildQuery(params)}`, { signal });
  },

  // 8. Diagnostics (Problem Panel)
  getDiagnostics(
    params: {
      rule_code?: string;
      severity?: string;
      ministry?: string;
      fiscal_year?: number | null;
      target_type?: string;
      target_id?: string;
      q?: string;
      limit?: number;
      offset?: number;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<DiagnosticsResponse>(`/api/diagnostics${buildQuery(params)}`, { signal });
  },

  // 9. Analytics Overview
  getAnalyticsOverview(fiscalYear?: number | null, signal?: AbortSignal) {
    const qs = buildQuery({ fiscal_year: fiscalYear ?? undefined });
    return requestJson<AnalyticsOverviewResponse>(`/api/analytics/overview${qs}`, { signal });
  },

  // 10. Workspace Projects, Annotations, History, Preferences
  getWorkspaceProjects(includeArchived = false, signal?: AbortSignal) {
    return requestJson<{ projects: WorkspaceProject[] }>(
      `/api/workspace/projects${buildQuery({ include_archived: includeArchived })}`,
      { signal }
    );
  },

  createWorkspaceProject(body: { name: string; description?: string; color?: string }) {
    return requestJson<{ project: WorkspaceProject }>('/api/workspace/projects', {
      method: 'POST',
      body: JSON.stringify(body),
    });
  },

  updateWorkspaceProject(
    id: string,
    body: { name?: string; description?: string; color?: string; pinned?: boolean; archived?: boolean }
  ) {
    return requestJson<{ project: WorkspaceProject }>(
      `/api/workspace/projects/${encodeURIComponent(id)}`,
      {
        method: 'PATCH',
        body: JSON.stringify(body),
      }
    );
  },

  deleteWorkspaceProject(id: string) {
    return requestJson<{ deleted: boolean; id: string }>(
      `/api/workspace/projects/${encodeURIComponent(id)}`,
      { method: 'DELETE' }
    );
  },

  getAnnotations(
    params: {
      workspace_project_id?: string;
      target_type?: string;
      target_id?: string;
      fiscal_year?: number | null;
    } = {},
    signal?: AbortSignal
  ) {
    return requestJson<{ annotations: WorkspaceAnnotation[] }>(
      `/api/workspace/annotations${buildQuery(params)}`,
      { signal }
    );
  },

  createAnnotation(body: {
    workspace_project_id?: string;
    target_type: string;
    target_id: string;
    fiscal_year?: number | null;
    target_title?: string;
    anchor_line?: number;
    quote_text?: string;
    memo: string;
    color?: string;
    tags?: string[];
  }) {
    return requestJson<{ annotation: WorkspaceAnnotation }>('/api/workspace/annotations', {
      method: 'POST',
      body: JSON.stringify(body),
    });
  },

  updateAnnotation(
    id: string,
    body: { memo?: string; color?: string; tags?: string[]; workspace_project_id?: string }
  ) {
    return requestJson<{ annotation: WorkspaceAnnotation }>(
      `/api/workspace/annotations/${encodeURIComponent(id)}`,
      {
        method: 'PATCH',
        body: JSON.stringify(body),
      }
    );
  },

  deleteAnnotation(id: string) {
    return requestJson<{ deleted: boolean; id: string }>(
      `/api/workspace/annotations/${encodeURIComponent(id)}`,
      { method: 'DELETE' }
    );
  },

  getHistory(params: { kind?: string; limit?: number } = {}, signal?: AbortSignal) {
    return requestJson<{ items: ActivityHistoryItem[] }>(
      `/api/history${buildQuery(params)}`,
      { signal }
    );
  },

  recordHistory(body: {
    kind: string;
    title: string;
    query_text?: string;
    target_type?: string;
    target_id?: string;
    fiscal_year?: number | null;
    metadata?: Record<string, unknown>;
  }) {
    return requestJson<{ item: ActivityHistoryItem }>('/api/history', {
      method: 'POST',
      body: JSON.stringify(body),
    });
  },

  clearHistory() {
    return requestJson<{ cleared: boolean }>('/api/history', { method: 'DELETE' });
  },

  getPreferences(signal?: AbortSignal) {
    return requestJson<{ prefs: UserPreferences }>('/api/preferences', { signal });
  },

  updatePreferences(prefs: Partial<UserPreferences>) {
    return requestJson<{ prefs: UserPreferences }>('/api/preferences', {
      method: 'PUT',
      body: JSON.stringify({ prefs }),
    });
  },

  // 11. AI RAG & Draft Checker
  getAiStatus(signal?: AbortSignal) {
    return requestJson<AiStatusResponse>('/api/ai/status', { signal });
  },

  getAiSettings(signal?: AbortSignal) {
    return requestJson<AiSettingsResponse>('/api/ai/settings', { signal });
  },

  updateAiSettings(body: {
    active_provider?: string;
    active_model?: string;
    base_url?: string;
    temperature?: number;
    thinking_mode?: string;
    api_key_provider?: string;
    api_key?: string;
  }) {
    return requestJson<AiSettingsResponse>('/api/ai/settings', {
      method: 'PUT',
      body: JSON.stringify(body),
    });
  },

  getAiSessions(
    params: { workspace_project_id?: string; include_archived?: boolean } = {},
    signal?: AbortSignal
  ) {
    return requestJson<{ sessions: AiSessionSummary[] }>(
      `/api/ai/sessions${buildQuery(params)}`,
      { signal }
    );
  },

  createAiSession(body: {
    title?: string;
    context_type?: string;
    context_id?: string | null;
    fiscal_year?: number | null;
    workspace_project_id?: string;
  }) {
    return requestJson<{ session: AiSessionSummary }>('/api/ai/sessions', {
      method: 'POST',
      body: JSON.stringify(body),
    });
  },

  getAiSessionDetail(id: string, signal?: AbortSignal) {
    return requestJson<{ session: AiSessionSummary; messages: AiMessage[] }>(
      `/api/ai/sessions/${encodeURIComponent(id)}`,
      { signal }
    );
  },

  updateAiSession(
    id: string,
    body: { title?: string; pinned?: boolean; archived?: boolean; workspace_project_id?: string }
  ) {
    return requestJson<{ session: AiSessionSummary }>(
      `/api/ai/sessions/${encodeURIComponent(id)}`,
      {
        method: 'PATCH',
        body: JSON.stringify(body),
      }
    );
  },

  deleteAiSession(id: string) {
    return requestJson<{ deleted: boolean; id: string }>(
      `/api/ai/sessions/${encodeURIComponent(id)}`,
      { method: 'DELETE' }
    );
  },

  async streamAiChat(
    body: {
      session_id?: string | null;
      message: string;
      action?: string;
      context_type?: string;
      context_id?: string | null;
      fiscal_year?: number | null;
      workspace_project_id?: string;
      thinking_mode?: string;
      stream?: boolean;
    },
    handlers: StreamChatHandlers,
    signal?: AbortSignal
  ): Promise<void> {
    const res = await fetch('/api/ai/chat', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Accept: 'text/event-stream',
      },
      body: JSON.stringify({ ...body, stream: true }),
      signal,
    });

    if (!res.ok) {
      let msg = `HTTP ${res.status}`;
      try {
        const err = await res.json();
        msg = err?.error?.message || msg;
      } catch {
        // ignore
      }
      throw new ApiError(res.status, 'AI_CHAT_ERROR', msg);
    }

    const contentType = res.headers.get('content-type') || '';
    if (!contentType.includes('text/event-stream') || !res.body) {
      // Non-streaming JSON fallback
      const data = (await res.json()) as { session_id: string; message: AiMessage };
      handlers.onMeta?.({
        session_id: data.session_id,
        provider: data.message?.provider_used || undefined,
        model: data.message?.model_used || undefined,
      });
      if (data.message?.citations) handlers.onCitations?.(data.message.citations);
      if (data.message?.content) handlers.onDelta?.(data.message.content);
      handlers.onDone?.({
        session_id: data.session_id,
        message_id: data.message?.id,
        content: data.message?.content || '',
        citations: data.message?.citations || [],
        thinking_steps: data.message?.thinking_steps || [],
        provider_used: data.message?.provider_used || undefined,
        model_used: data.message?.model_used || undefined,
        fallback_notice: data.message?.fallback_notice ?? null,
        latency_ms: data.message?.latency_ms ?? 0,
      });
      return;
    }

    const reader = res.body.getReader();
    const decoder = new TextDecoder('utf-8');
    let buffer = '';

    const processEventBlock = (rawBlock: string) => {
      const lines = rawBlock.split('\n');
      let eventName = 'message';
      const dataLines: string[] = [];

      for (const rawLine of lines) {
        const line = rawLine.replace(/\r$/, '');
        if (!line || line.startsWith(':')) continue;
        if (line.startsWith('event:')) {
          eventName = line.slice(6).trim();
        } else if (line.startsWith('data:')) {
          dataLines.push(line.slice(5).trimStart());
        }
      }

      if (dataLines.length === 0) return;
      const rawData = dataLines.join('\n');
      let parsed: Record<string, unknown> | null = null;
      try {
        parsed = JSON.parse(rawData);
      } catch {
        if (eventName === 'delta') {
          handlers.onDelta?.(rawData);
        }
        return;
      }

      if (!parsed) return;
      switch (eventName) {
        case 'meta':
          handlers.onMeta?.(parsed as { session_id?: string; provider?: string; model?: string });
          break;
        case 'thinking':
          handlers.onThinking?.({
            step: String(parsed.step || 'thinking'),
            detail: String(parsed.detail || ''),
          });
          break;
        case 'citations':
          if (Array.isArray(parsed.citations)) {
            handlers.onCitations?.(parsed.citations as AiCitation[]);
          }
          break;
        case 'delta':
          if (typeof parsed.text === 'string') {
            handlers.onDelta?.(parsed.text);
          }
          break;
        case 'done':
          handlers.onDone?.(
            parsed as {
              session_id: string;
              message_id?: string;
              content: string;
              citations: AiCitation[];
              thinking_steps?: AiThinkingStep[];
              provider_used?: string;
              model_used?: string;
              fallback_notice?: string | null;
              latency_ms?: number;
            }
          );
          break;
        case 'error':
          handlers.onError?.(String(parsed.error || 'AI ストリーミングエラー'));
          break;
      }
    };

    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      buffer += decoder.decode(value, { stream: true });
      const blocks = buffer.split(/\r?\n\r?\n/);
      buffer = blocks.pop() || '';
      for (const block of blocks) {
        if (block.trim()) processEventBlock(block);
      }
    }
    if (buffer.trim()) {
      processEventBlock(buffer);
    }
  },

  checkDraft(
    body: { draft_text: string; title?: string; fiscal_year?: number | null },
    signal?: AbortSignal
  ) {
    return requestJson<DraftCheckResponse>('/api/ai/check-draft', {
      method: 'POST',
      body: JSON.stringify(body),
      signal,
    });
  },
};
