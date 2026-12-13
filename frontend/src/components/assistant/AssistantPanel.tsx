import { useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  Brain,
  Building2,
  ChevronDown,
  ChevronUp,
  FileCheck2,
  FileQuestion,
  FolderTree,
  History,
  Landmark,
  Loader2,
  Plus,
  SendHorizontal,
  Settings,
  Sparkles,
  Trash2,
  Wallet,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  AiCitation,
  AiMessage,
  AiSessionSummary,
  AiSettingsResponse,
  AiStatusResponse,
  AiThinkingStep,
  DraftCheckResponse,
  EditorTab,
  NavTarget,
} from '../../types/api';
import { formatYen, getSeverityStyle } from '../../utils/format';
import { SafeMarkdown } from './SafeMarkdown';

interface AssistantPanelProps {
  open: boolean;
  width: number;
  activeTab: EditorTab | null;
  fiscalYear: number | null;
  activeWorkspaceProjectId: string;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
  onClose: () => void;
}

interface LocalChatTurn {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  thinkingSteps?: AiThinkingStep[];
  citations?: AiCitation[];
  providerUsed?: string | null;
  modelUsed?: string | null;
  fallbackNotice?: string | null;
  latencyMs?: number;
  streaming?: boolean;
  error?: string;
}

function CitationCard({
  citation,
  onNavigate,
}: {
  citation: AiCitation;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}) {
  const getIcon = () => {
    switch (citation.kind) {
      case 'project':
        return <FolderTree className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-primary)' }} />;
      case 'speech':
        return <Landmark className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-diet)' }} />;
      case 'recipient':
        return <Building2 className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-recipient)' }} />;
      case 'question':
        return <FileQuestion className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-question)' }} />;
      case 'budget':
        return <Wallet className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-budget)' }} />;
      default:
        return <AlertTriangle className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--note-amber)' }} />;
    }
  };

  const handleClick = (e: React.MouseEvent) => {
    const toSide = e.metaKey || e.ctrlKey;
    if (citation.kind === 'speech') {
      onNavigate({ kind: 'speech', id: citation.id, title: citation.title }, toSide);
    } else if (citation.kind === 'recipient') {
      onNavigate(
        { kind: 'recipient', id: citation.id, title: citation.title, fiscalYear: citation.fiscal_year },
        toSide
      );
    } else if (citation.kind === 'question') {
      onNavigate({ kind: 'question', id: citation.id, title: citation.title }, toSide);
    } else if (citation.kind === 'budget') {
      onNavigate(
        {
          kind: 'budgets',
          id: `budgets-${citation.fiscal_year || 'latest'}`,
          title: citation.title,
          fiscalYear: citation.fiscal_year,
          budgetQuery: citation.title,
        },
        toSide
      );
    } else {
      onNavigate(
        {
          kind: 'project',
          id: citation.id,
          title: citation.title,
          fiscalYear: citation.fiscal_year,
        },
        toSide
      );
    }
  };

  return (
    <button
      type="button"
      onClick={handleClick}
      className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer flex items-start gap-2 transition-colors"
      style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
    >
      <div className="mt-0.5">{getIcon()}</div>
      <div className="min-w-0 flex-1 space-y-0.5">
        <div className="text-[11.5px] font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
          {citation.title}
        </div>
        {citation.subtitle && (
          <div className="font-mono-ide text-[10px] truncate" style={{ color: 'var(--text-muted)' }}>
            {citation.subtitle}
          </div>
        )}
        {citation.snippet && (
          <div className="text-[10.5px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
            {citation.snippet}
          </div>
        )}
      </div>
    </button>
  );
}

export function AssistantPanel({
  open,
  width,
  activeTab,
  fiscalYear,
  activeWorkspaceProjectId,
  onNavigate,
  onClose,
}: AssistantPanelProps) {
  const [modeTab, setModeTab] = useState<'chat' | 'draft'>('chat');

  // AI Status & Settings
  const [status, setStatus] = useState<AiStatusResponse | null>(null);
  const [settings, setSettings] = useState<AiSettingsResponse | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [cfgProvider, setCfgProvider] = useState('local');
  const [cfgModel, setCfgModel] = useState('grounded-rag-v1');
  const [cfgBaseUrl, setCfgBaseUrl] = useState('');
  const [cfgApiKey, setCfgApiKey] = useState('');
  const [cfgSaving, setCfgSaving] = useState(false);

  // Sessions & Chat
  const [sessionsOpen, setSessionsOpen] = useState(false);
  const [sessions, setSessions] = useState<AiSessionSummary[]>([]);
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [turns, setTurns] = useState<LocalChatTurn[]>([]);
  const [input, setInput] = useState('');
  const [streaming, setStreaming] = useState(false);
  const [expandedThinking, setExpandedThinking] = useState<Record<string, boolean>>({});
  const abortRef = useRef<AbortController | null>(null);
  const bottomRef = useRef<HTMLDivElement | null>(null);

  // Draft Checker
  const [draftTitle, setDraftTitle] = useState('');
  const [draftText, setDraftText] = useState('');
  const [draftChecking, setDraftChecking] = useState(false);
  const [draftResult, setDraftResult] = useState<DraftCheckResponse | null>(null);
  const [draftError, setDraftError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    api
      .getAiStatus()
      .then((res) => setStatus(res))
      .catch(() => {});
    api
      .getAiSettings()
      .then((res) => {
        setSettings(res);
        setCfgProvider(res.active_provider);
        setCfgModel(res.active_model);
        setCfgBaseUrl(res.base_url || '');
      })
      .catch(() => {});
    api
      .getAiSessions({ workspace_project_id: activeWorkspaceProjectId })
      .then((res) => setSessions(res.sessions))
      .catch(() => {});
  }, [open, activeWorkspaceProjectId]);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [turns.length, streaming]);

  if (!open) return null;

  const loadSession = async (id: string) => {
    try {
      const res = await api.getAiSessionDetail(id);
      setActiveSessionId(id);
      setTurns(
        res.messages.map((m: AiMessage) => ({
          id: m.id,
          role: m.role === 'user' ? 'user' : 'assistant',
          content: m.content,
          thinkingSteps: m.thinking_steps,
          citations: m.citations,
          providerUsed: m.provider_used,
          modelUsed: m.model_used,
          fallbackNotice: m.fallback_notice,
          latencyMs: m.latency_ms,
        }))
      );
      setSessionsOpen(false);
    } catch {
      // ignore
    }
  };

  const handleDeleteSession = async (id: string, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      await api.deleteAiSession(id);
      setSessions((prev) => prev.filter((s) => s.id !== id));
      if (activeSessionId === id) {
        setActiveSessionId(null);
        setTurns([]);
      }
    } catch {
      // ignore
    }
  };

  const handleSaveSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    setCfgSaving(true);
    try {
      const updated = await api.updateAiSettings({
        active_provider: cfgProvider,
        active_model: cfgModel,
        base_url: cfgBaseUrl,
        ...(cfgApiKey.trim()
          ? { api_key_provider: cfgProvider, api_key: cfgApiKey.trim() }
          : {}),
      });
      setSettings(updated);
      setCfgApiKey('');
      setSettingsOpen(false);
      api.getAiStatus().then(setStatus).catch(() => {});
    } catch {
      // ignore
    } finally {
      setCfgSaving(false);
    }
  };

  const sendPrompt = async (promptText: string) => {
    const trimmed = promptText.trim();
    if (!trimmed || streaming) return;

    const userTurn: LocalChatTurn = {
      id: `u-${Date.now()}`,
      role: 'user',
      content: trimmed,
    };
    const asstId = `a-${Date.now() + 1}`;
    const asstTurn: LocalChatTurn = {
      id: asstId,
      role: 'assistant',
      content: '',
      thinkingSteps: [],
      citations: [],
      streaming: true,
    };

    setTurns((prev) => [...prev, userTurn, asstTurn]);
    setInput('');
    setStreaming(true);

    const controller = new AbortController();
    abortRef.current = controller;

    const contextType = activeTab ? activeTab.kind : 'general';
    const contextId = activeTab ? activeTab.id : null;

    try {
      await api.streamAiChat(
        {
          session_id: activeSessionId,
          message: trimmed,
          action: 'chat',
          context_type: contextType,
          context_id: contextId,
          fiscal_year: activeTab?.fiscalYear ?? fiscalYear,
          workspace_project_id: activeWorkspaceProjectId,
          thinking_mode: settings?.thinking_mode || 'balanced',
          stream: true,
        },
        {
          onMeta: (meta) => {
            if (meta.session_id) setActiveSessionId(meta.session_id);
            setTurns((prev) =>
              prev.map((t) =>
                t.id === asstId
                  ? { ...t, providerUsed: meta.provider, modelUsed: meta.model }
                  : t
              )
            );
          },
          onThinking: (step) => {
            setTurns((prev) =>
              prev.map((t) =>
                t.id === asstId
                  ? { ...t, thinkingSteps: [...(t.thinkingSteps || []), step] }
                  : t
              )
            );
          },
          onCitations: (citations) => {
            setTurns((prev) =>
              prev.map((t) => (t.id === asstId ? { ...t, citations } : t))
            );
          },
          onDelta: (text) => {
            setTurns((prev) =>
              prev.map((t) =>
                t.id === asstId ? { ...t, content: t.content + text } : t
              )
            );
          },
          onDone: (payload) => {
            if (payload.session_id) setActiveSessionId(payload.session_id);
            setTurns((prev) =>
              prev.map((t) =>
                t.id === asstId
                  ? {
                      ...t,
                      content: payload.content || t.content,
                      citations: payload.citations?.length ? payload.citations : t.citations,
                      thinkingSteps: payload.thinking_steps?.length
                        ? payload.thinking_steps
                        : t.thinkingSteps,
                      providerUsed: payload.provider_used || t.providerUsed,
                      modelUsed: payload.model_used || t.modelUsed,
                      fallbackNotice: payload.fallback_notice ?? null,
                      latencyMs: payload.latency_ms,
                      streaming: false,
                    }
                  : t
              )
            );
            api
              .getAiSessions({ workspace_project_id: activeWorkspaceProjectId })
              .then((res) => setSessions(res.sessions))
              .catch(() => {});
          },
          onError: (errMsg) => {
            setTurns((prev) =>
              prev.map((t) =>
                t.id === asstId ? { ...t, streaming: false, error: errMsg } : t
              )
            );
          },
        },
        controller.signal
      );
    } catch (err) {
      if ((err as Error)?.name !== 'AbortError') {
        const msg = err instanceof Error ? err.message : 'AI 応答の取得に失敗しました';
        setTurns((prev) =>
          prev.map((t) =>
            t.id === asstId ? { ...t, streaming: false, error: msg } : t
          )
        );
      }
    } finally {
      setStreaming(false);
      abortRef.current = null;
    }
  };

  const handleCheckDraft = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!draftText.trim() || draftChecking) return;
    setDraftChecking(true);
    setDraftError(null);
    try {
      const res = await api.checkDraft({
        draft_text: draftText.trim(),
        title: draftTitle.trim() || '政策・答弁ドラフト案',
        fiscal_year: fiscalYear,
      });
      setDraftResult(res);
    } catch (err) {
      setDraftError(err instanceof Error ? err.message : '整合性チェックに失敗しました');
    } finally {
      setDraftChecking(false);
    }
  };

  const quickPrompts =
    activeTab?.kind === 'project'
      ? [
          `「${activeTab.title}」の執行率・再委託リスク・国会での議論を要約して`,
          `この事業の支出先と随意契約・一者応札の妥当性を精査して`,
        ]
      : activeTab?.kind === 'speech'
        ? [
            `この国会発言の主張・答弁の要点を整理し、関連行政事業の予算実績と照合して`,
            `この発言に出てくる政策課題について他の委員会の関連発言を探して`,
          ]
        : activeTab?.kind === 'recipient'
          ? [
              `「${activeTab.title}」の全省庁にわたる受注構造と随意契約の傾向を分析して`,
            ]
          : [
              '執行率が低い主要事業と再委託が深い事業を挙げて比較して',
              'デジタル関連予算における主な支出先法人と国会での論点を要約して',
            ];

  return (
    <aside
      style={{
        width: `${width}px`,
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
      className="shrink-0 h-full border-l flex flex-col min-h-0 overflow-hidden"
      data-testid="ai-drawer"
    >
      {/* Top Bar */}
      <div
        className="h-9 px-2.5 border-b flex items-center justify-between gap-1 shrink-0"
        style={{ borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setModeTab('chat')}
            className="h-7 px-2 rounded text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer"
            style={{
              backgroundColor: modeTab === 'chat' ? 'var(--accent-ai-bg)' : 'transparent',
              color: modeTab === 'chat' ? 'var(--accent-ai)' : 'var(--text-muted)',
            }}
          >
            <Sparkles className="w-3.5 h-3.5" />
            <span>政策・答弁 RAG</span>
          </button>
          <button
            type="button"
            onClick={() => setModeTab('draft')}
            className="h-7 px-2 rounded text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer"
            style={{
              backgroundColor: modeTab === 'draft' ? 'var(--accent-ai-bg)' : 'transparent',
              color: modeTab === 'draft' ? 'var(--accent-ai)' : 'var(--text-muted)',
            }}
          >
            <FileCheck2 className="w-3.5 h-3.5" />
            <span>ドラフト検証</span>
          </button>
        </div>

        <div className="flex items-center gap-0.5">
          {modeTab === 'chat' && (
            <>
              <button
                type="button"
                onClick={() => {
                  setActiveSessionId(null);
                  setTurns([]);
                  setSessionsOpen(false);
                }}
                title="新しいチャット"
                className="p-1 rounded hover:bg-white/10 cursor-pointer"
                style={{ color: 'var(--text-secondary)' }}
              >
                <Plus className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => {
                  setSessionsOpen((v) => !v);
                  setSettingsOpen(false);
                }}
                title="チャット履歴"
                className="p-1 rounded hover:bg-white/10 cursor-pointer"
                style={{ color: sessionsOpen ? 'var(--accent-ai)' : 'var(--text-secondary)' }}
              >
                <History className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                onClick={() => {
                  setSettingsOpen((v) => !v);
                  setSessionsOpen(false);
                }}
                title="AI プロバイダ設定"
                className="p-1 rounded hover:bg-white/10 cursor-pointer"
                style={{ color: settingsOpen ? 'var(--accent-ai)' : 'var(--text-secondary)' }}
              >
                <Settings className="w-3.5 h-3.5" />
              </button>
            </>
          )}
          <button
            type="button"
            onClick={onClose}
            title="AI パネルを閉じる (⌘I)"
            className="p-1 rounded hover:bg-white/10 cursor-pointer"
            style={{ color: 'var(--text-muted)' }}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {modeTab === 'chat' ? (
        <div className="flex-1 flex flex-col min-h-0 overflow-hidden">
          {/* Provider Status Sub-strip */}
          <div
            className="px-3 py-1.5 border-b flex items-center justify-between text-[10.5px] font-mono-ide shrink-0"
            style={{ backgroundColor: 'var(--bg-gutter)', borderColor: 'var(--border-subtle)' }}
          >
            <span style={{ color: 'var(--accent-ai)' }}>
              {status?.active_provider || 'local'} · {status?.active_model || 'grounded-rag-v1'}
            </span>
            {activeTab && (
              <span className="truncate max-w-[160px]" style={{ color: 'var(--text-muted)' }}>
                参照中: {activeTab.title}
              </span>
            )}
          </div>

          {/* Settings Drawer */}
          {settingsOpen && (
            <form
              onSubmit={handleSaveSettings}
              className="p-3 border-b space-y-2 text-xs shrink-0"
              style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-default)' }}
            >
              <div className="font-semibold text-[11px]">AI プロバイダ・モデル設定</div>
              <select
                value={cfgProvider}
                onChange={(e) => {
                  const next = e.target.value;
                  setCfgProvider(next);
                  const found = status?.providers.find((p) => p.id === next);
                  if (found) {
                    setCfgModel(found.default_model);
                    setCfgBaseUrl(found.base_url);
                  }
                }}
                className="w-full h-7 px-2 rounded border text-xs outline-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              >
                {(status?.providers || [{ id: 'local', label: 'ローカル Grounded RAG' }]).map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.label}
                  </option>
                ))}
              </select>
              <input
                type="text"
                value={cfgModel}
                onChange={(e) => setCfgModel(e.target.value)}
                placeholder="モデル名"
                className="w-full h-7 px-2 rounded border text-xs font-mono-ide outline-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              />
              {cfgProvider !== 'local' && (
                <>
                  <input
                    type="text"
                    value={cfgBaseUrl}
                    onChange={(e) => setCfgBaseUrl(e.target.value)}
                    placeholder="Base URL（任意）"
                    className="w-full h-7 px-2 rounded border text-xs font-mono-ide outline-none"
                    style={{
                      backgroundColor: 'var(--bg-input)',
                      borderColor: 'var(--border-default)',
                      color: 'var(--text-primary)',
                    }}
                  />
                  <input
                    type="password"
                    value={cfgApiKey}
                    onChange={(e) => setCfgApiKey(e.target.value)}
                    placeholder="API キー（変更する場合のみ入力）"
                    className="w-full h-7 px-2 rounded border text-xs font-mono-ide outline-none"
                    style={{
                      backgroundColor: 'var(--bg-input)',
                      borderColor: 'var(--border-default)',
                      color: 'var(--text-primary)',
                    }}
                  />
                </>
              )}
              <div className="flex justify-end gap-1.5">
                <button
                  type="button"
                  onClick={() => setSettingsOpen(false)}
                  className="h-6 px-2 rounded border text-[11px] cursor-pointer"
                  style={{ borderColor: 'var(--border-default)' }}
                >
                  閉じる
                </button>
                <button
                  type="submit"
                  disabled={cfgSaving}
                  className="h-6 px-3 rounded text-[11px] font-semibold cursor-pointer"
                  style={{ backgroundColor: 'var(--accent-ai)', color: '#0d1117' }}
                >
                  保存
                </button>
              </div>
            </form>
          )}

          {/* Sessions History Drawer */}
          {sessionsOpen && (
            <div
              className="p-2.5 border-b max-h-56 overflow-y-auto space-y-1 shrink-0"
              style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-default)' }}
            >
              <div className="text-[10.5px] font-semibold px-1" style={{ color: 'var(--text-muted)' }}>
                過去のチャットセッション ({sessions.length})
              </div>
              {sessions.length === 0 ? (
                <div className="text-xs px-1 py-2" style={{ color: 'var(--text-muted)' }}>
                  履歴はまだありません
                </div>
              ) : (
                sessions.map((s) => (
                  <div
                    key={s.id}
                    onClick={() => loadSession(s.id)}
                    className="px-2 py-1.5 rounded-md flex items-center justify-between gap-2 text-xs cursor-pointer hover:bg-white/5"
                    style={{
                      backgroundColor: activeSessionId === s.id ? 'var(--accent-ai-bg)' : 'transparent',
                    }}
                  >
                    <span className="truncate font-medium">{s.title}</span>
                    <button
                      type="button"
                      onClick={(e) => handleDeleteSession(s.id, e)}
                      className="p-0.5 rounded hover:bg-white/10 shrink-0 cursor-pointer"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <Trash2 className="w-3 h-3" />
                    </button>
                  </div>
                ))
              )}
            </div>
          )}

          {/* Messages */}
          <div className="flex-1 overflow-y-auto p-3 space-y-3">
            {turns.length === 0 ? (
              <div className="py-6 space-y-4">
                <div className="text-center space-y-1.5">
                  <Sparkles className="w-6 h-6 mx-auto" style={{ color: 'var(--accent-ai)' }} />
                  <div className="text-xs font-bold">AI 政策・答弁 Grounded RAG</div>
                  <p className="text-[11px] m-0" style={{ color: 'var(--text-muted)' }}>
                    PGroonga で行政事業・支出先・国会発言・健全性 Linter を検索し、根拠リンク付きで回答します。
                  </p>
                </div>

                <div className="space-y-1.5">
                  <div className="text-[10.5px] font-semibold" style={{ color: 'var(--text-muted)' }}>
                    クイック分析プロンプト
                  </div>
                  {quickPrompts.map((p) => (
                    <button
                      key={p}
                      type="button"
                      onClick={() => sendPrompt(p)}
                      className="w-full text-left p-2.5 rounded-lg border text-xs hover:bg-white/5 cursor-pointer transition-colors"
                      style={{
                        backgroundColor: 'var(--bg-canvas)',
                        borderColor: 'var(--border-default)',
                        color: 'var(--text-primary)',
                      }}
                    >
                      {p}
                    </button>
                  ))}
                </div>
              </div>
            ) : (
              turns.map((turn) => (
                <div
                  key={turn.id}
                  className={`space-y-2 ${turn.role === 'user' ? 'pl-6' : ''}`}
                >
                  {turn.role === 'user' ? (
                    <div
                      className="p-2.5 rounded-xl border text-xs leading-relaxed whitespace-pre-wrap"
                      style={{
                        backgroundColor: 'var(--accent-ref-bg)',
                        borderColor: 'var(--accent-ref-border)',
                        color: 'var(--text-primary)',
                      }}
                    >
                      {turn.content}
                    </div>
                  ) : (
                    <div
                      className="p-3 rounded-xl border space-y-2.5"
                      style={{
                        backgroundColor: 'var(--bg-elevated)',
                        borderColor: 'var(--border-default)',
                      }}
                    >
                      {/* Thinking Steps Accordion */}
                      {turn.thinkingSteps && turn.thinkingSteps.length > 0 && (
                        <div
                          className="rounded-lg border overflow-hidden text-[11px]"
                          style={{
                            backgroundColor: 'var(--bg-canvas)',
                            borderColor: 'var(--border-subtle)',
                          }}
                        >
                          <button
                            type="button"
                            onClick={() =>
                              setExpandedThinking((prev) => ({ ...prev, [turn.id]: !prev[turn.id] }))
                            }
                            className="w-full px-2.5 py-1.5 flex items-center justify-between cursor-pointer"
                            style={{ color: 'var(--accent-ai)' }}
                          >
                            <span className="inline-flex items-center gap-1.5 font-medium">
                              <Brain className="w-3 h-3" />
                              <span>
                                検索・推論トレース ({turn.thinkingSteps.length}ステップ)
                              </span>
                            </span>
                            {expandedThinking[turn.id] ? (
                              <ChevronUp className="w-3 h-3" />
                            ) : (
                              <ChevronDown className="w-3 h-3" />
                            )}
                          </button>
                          {(expandedThinking[turn.id] || turn.streaming) && (
                            <div
                              className="px-2.5 pb-2 space-y-1 border-t pt-1.5 font-mono-ide text-[10.5px]"
                              style={{ borderColor: 'var(--border-subtle)', color: 'var(--text-muted)' }}
                            >
                              {turn.thinkingSteps.map((st, idx) => (
                                <div key={idx}>
                                  <strong style={{ color: 'var(--text-secondary)' }}>[{st.step}]</strong>{' '}
                                  {st.detail}
                                </div>
                              ))}
                            </div>
                          )}
                        </div>
                      )}

                      {turn.error ? (
                        <div className="text-xs" style={{ color: 'var(--note-rose)' }}>
                          {turn.error}
                        </div>
                      ) : turn.content ? (
                        <SafeMarkdown markdown={turn.content} />
                      ) : turn.streaming ? (
                        <div className="flex items-center gap-1.5 text-xs" style={{ color: 'var(--text-muted)' }}>
                          <Loader2 className="w-3.5 h-3.5 animate-spin" />
                          <span>根拠データを検索・生成中…</span>
                        </div>
                      ) : null}

                      {turn.fallbackNotice && (
                        <div
                          className="p-2 rounded border text-[10.5px]"
                          style={{
                            backgroundColor: 'var(--note-amber-bg)',
                            borderColor: 'var(--note-amber-border)',
                            color: 'var(--note-amber)',
                          }}
                        >
                          {turn.fallbackNotice}
                        </div>
                      )}

                      {/* Clickable Citations */}
                      {turn.citations && turn.citations.length > 0 && (
                        <div className="space-y-1.5 pt-1 border-t" style={{ borderColor: 'var(--border-subtle)' }}>
                          <div className="text-[10.5px] font-semibold" style={{ color: 'var(--text-muted)' }}>
                            根拠データ引用 ({turn.citations.length}件 · クリックで開く)
                          </div>
                          <div className="space-y-1">
                            {turn.citations.map((cit, i) => (
                              <CitationCard
                                key={`${cit.kind}:${cit.id}:${i}`}
                                citation={cit}
                                onNavigate={onNavigate}
                              />
                            ))}
                          </div>
                        </div>
                      )}

                      {/* Footer Meta */}
                      {!turn.streaming && (turn.providerUsed || turn.latencyMs) && (
                        <div className="flex items-center justify-between font-mono-ide text-[9.5px]" style={{ color: 'var(--text-muted)' }}>
                          <span>
                            {turn.providerUsed} {turn.modelUsed ? `/ ${turn.modelUsed}` : ''}
                          </span>
                          {turn.latencyMs !== undefined && <span>{turn.latencyMs}ms</span>}
                        </div>
                      )}
                    </div>
                  )}
                </div>
              ))
            )}
            <div ref={bottomRef} />
          </div>

          {/* Input Box */}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              sendPrompt(input);
            }}
            className="p-2.5 border-t shrink-0 space-y-1.5"
            style={{ borderColor: 'var(--border-default)' }}
          >
            <div className="flex items-end gap-1.5">
              <textarea
                rows={2}
                value={input}
                onChange={(e) => setInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) {
                    e.preventDefault();
                    sendPrompt(input);
                  }
                }}
                placeholder="質問を入力…（⌘+Enter で送信）"
                className="flex-1 p-2 rounded-lg border text-xs outline-none resize-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              />
              <button
                type="submit"
                disabled={streaming || !input.trim()}
                className="h-9 px-3 rounded-lg flex items-center justify-center cursor-pointer disabled:opacity-40 shrink-0"
                style={{ backgroundColor: 'var(--accent-ai)', color: '#0d1117' }}
              >
                {streaming ? (
                  <Loader2 className="w-4 h-4 animate-spin" />
                ) : (
                  <SendHorizontal className="w-4 h-4" />
                )}
              </button>
            </div>
          </form>
        </div>
      ) : (
        /* Tab 2: Draft Consistency Checker */
        <div className="flex-1 flex flex-col min-h-0 overflow-y-auto p-3 space-y-3">
          <form onSubmit={handleCheckDraft} className="space-y-2">
            <div className="text-xs font-bold">答弁・政策ドラフト整合性チェッカー</div>
            <p className="text-[11px] m-0" style={{ color: 'var(--text-muted)' }}>
              答弁書や政策案を貼り付けると、RS 行政事業予算・随意契約実績・過去答弁・健全性 Linter と自動突合します。
            </p>
            <input
              type="text"
              value={draftTitle}
              onChange={(e) => setDraftTitle(e.target.value)}
              placeholder="ドラフト件名（例: 予算委員会 答弁案）"
              className="w-full h-7 px-2.5 rounded border text-xs outline-none"
              style={{
                backgroundColor: 'var(--bg-input)',
                borderColor: 'var(--border-default)',
                color: 'var(--text-primary)',
              }}
            />
            <textarea
              rows={6}
              required
              value={draftText}
              onChange={(e) => setDraftText(e.target.value)}
              placeholder="例: デジタル庁の○○事業は予算100億円であり、すべての契約が一般競争入札で適切に執行されています…"
              className="w-full p-2.5 rounded-lg border text-xs leading-relaxed outline-none resize-y"
              style={{
                backgroundColor: 'var(--bg-input)',
                borderColor: 'var(--border-default)',
                color: 'var(--text-primary)',
              }}
            />
            <button
              type="submit"
              disabled={draftChecking || !draftText.trim()}
              className="w-full h-8 rounded-lg text-xs font-semibold inline-flex items-center justify-center gap-1.5 cursor-pointer disabled:opacity-40"
              style={{ backgroundColor: 'var(--accent-ai)', color: '#0d1117' }}
            >
              {draftChecking ? (
                <>
                  <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  <span>整合性を検証中…</span>
                </>
              ) : (
                <>
                  <FileCheck2 className="w-3.5 h-3.5" />
                  <span>RS予算・過去答弁と整合性チェック</span>
                </>
              )}
            </button>
          </form>

          {draftError && (
            <div className="p-2.5 rounded-lg border text-xs" style={{ backgroundColor: 'var(--note-rose-bg)', borderColor: 'var(--note-rose-border)', color: 'var(--note-rose)' }}>
              {draftError}
            </div>
          )}

          {draftResult && (
            <div className="space-y-3">
              {/* Summary Card */}
              <div
                className="p-3 rounded-xl border space-y-1.5"
                style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-default)' }}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="text-xs font-bold">検証サマリー</span>
                  <span
                    className="px-2 py-0.5 rounded font-mono-ide text-[10.5px] font-bold uppercase"
                    style={{
                      backgroundColor:
                        draftResult.risk_level === 'high'
                          ? 'var(--note-rose-bg)'
                          : draftResult.risk_level === 'medium'
                            ? 'var(--note-amber-bg)'
                            : 'var(--note-emerald-bg)',
                      color:
                        draftResult.risk_level === 'high'
                          ? 'var(--note-rose)'
                          : draftResult.risk_level === 'medium'
                            ? 'var(--note-amber)'
                            : 'var(--note-emerald)',
                    }}
                  >
                    RISK: {draftResult.risk_level}
                  </span>
                </div>
                <div className="text-xs leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                  {draftResult.summary}
                </div>
                {draftResult.extracted_amounts.length > 0 && (
                  <div className="flex flex-wrap gap-1 pt-1">
                    {draftResult.extracted_amounts.map((a, i) => (
                      <span
                        key={i}
                        className="font-mono-ide text-[10px] px-1.5 py-0.5 rounded"
                        style={{ backgroundColor: 'var(--accent-budget-bg)', color: 'var(--accent-budget)' }}
                      >
                        抽出金額: {a.text} ({formatYen(a.yen)})
                      </span>
                    ))}
                  </div>
                )}
              </div>

              {/* Findings */}
              <div className="space-y-2">
                <div className="text-[11px] font-semibold" style={{ color: 'var(--text-secondary)' }}>
                  検出された整合性・リスク指摘 ({draftResult.findings.length}件)
                </div>
                {draftResult.findings.length === 0 ? (
                  <div className="p-3 rounded-lg border text-xs text-center" style={{ backgroundColor: 'var(--note-emerald-bg)', borderColor: 'var(--note-emerald-border)', color: 'var(--note-emerald)' }}>
                    重大な数値乖離・リスク警告は検出されませんでした
                  </div>
                ) : (
                  draftResult.findings.map((f, idx) => {
                    const st = getSeverityStyle(f.severity);
                    return (
                      <div
                        key={idx}
                        className="p-2.5 rounded-lg border space-y-2"
                        style={{ backgroundColor: st.bg, borderColor: st.border }}
                      >
                        <div className="space-y-0.5">
                          <div className="flex items-center gap-1.5 text-[10.5px] font-mono-ide font-bold" style={{ color: st.color }}>
                            <AlertTriangle className="w-3.5 h-3.5" />
                            <span>{f.category}</span>
                          </div>
                          <div className="text-xs font-bold" style={{ color: 'var(--text-primary)' }}>
                            {f.title}
                          </div>
                          <div className="text-[11px] leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                            {f.detail}
                          </div>
                        </div>
                        {f.citation && (
                          <CitationCard citation={f.citation} onNavigate={onNavigate} />
                        )}
                      </div>
                    );
                  })
                )}
              </div>
            </div>
          )}
        </div>
      )}
    </aside>
  );
}
