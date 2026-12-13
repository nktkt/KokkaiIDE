import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  BarChart3,
  FolderTree,
  Landmark,
  Loader2,
  Search,
  Sparkles,
  Wallet,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  EditorTab,
  NavTarget,
  PaneState,
  ProjectDetailResponse,
  ProjectSubMode,
  ProjectSummaryItem,
  QuestionDetailResponse,
  RecipientDetailResponse,
  SpeechDetailResponse,
  SpeechListItem,
  StatsResponse,
} from '../../types/api';
import { formatDateShort, formatNumber, formatRate, formatYen } from '../../utils/format';
import { KokkaiIdeLogo } from '../ide/KokkaiIdeLogo';
import { BudgetViewer } from './BudgetViewer';
import { MeetingViewer } from './MeetingViewer';
import { QuestionViewer } from './QuestionViewer';
import { RecipientViewer } from './RecipientViewer';
import { RsProjectViewer } from './RsProjectViewer';
import { SpeechViewer } from './SpeechViewer';
import { TabBar } from './TabBar';

interface EditorPaneProps {
  paneId: 'left' | 'right';
  pane: PaneState;
  isFocused: boolean;
  fiscalYear: number | null;
  stats: StatsResponse | null;
  onFocus: () => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onUpdateTab: (tabId: string, patch: Partial<EditorTab>) => void;
  onGoBack: () => void;
  onGoForward: () => void;
  onCloseSplitPane?: () => void;
  onNavigate: (target: NavTarget, fromPane: 'left' | 'right', toSide?: boolean) => void;
  onSearchTerm: (q: string) => void;
  onQuickAddNote: (targetType: string, targetId: string, targetTitle: string, fiscalYear: number | null, quoteText: string, anchorLine: number) => void;
  onOpenCommandPalette: () => void;
  onOpenAnalytics: () => void;
  onOpenProblems: () => void;
  onOpenAi: () => void;
  onLoadedProjectDetail?: (detail: ProjectDetailResponse) => void;
  onLoadedSpeechDetail?: (detail: SpeechDetailResponse) => void;
  onLoadedRecipientDetail?: (detail: RecipientDetailResponse) => void;
  onLoadedQuestionDetail?: (detail: QuestionDetailResponse) => void;
}

function WelcomeDashboard({
  fiscalYear,
  stats,
  onNavigate,
  onOpenCommandPalette,
  onOpenAnalytics,
  onOpenProblems,
  onOpenAi,
}: {
  fiscalYear: number | null;
  stats: StatsResponse | null;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
  onOpenCommandPalette: () => void;
  onOpenAnalytics: () => void;
  onOpenProblems: () => void;
  onOpenAi: () => void;
}) {
  const [topProjects, setTopProjects] = useState<ProjectSummaryItem[]>([]);
  const [recentSpeeches, setRecentSpeeches] = useState<SpeechListItem[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    Promise.all([
      api
        .getProjects({ fiscal_year: fiscalYear ?? undefined, sort: 'budget_desc', limit: 6 }, controller.signal)
        .then((r) => r.items)
        .catch(() => [] as ProjectSummaryItem[]),
      api
        .getSpeeches({ limit: 5 }, controller.signal)
        .then((r) => r.items)
        .catch(() => [] as SpeechListItem[]),
    ])
      .then(([pItems, sItems]) => {
        if (!controller.signal.aborted) {
          setTopProjects(pItems);
          setRecentSpeeches(sItems);
        }
      })
      .finally(() => {
        if (!controller.signal.aborted) setLoading(false);
      });

    return () => controller.abort();
  }, [fiscalYear]);

  return (
    <div className="flex-1 overflow-y-auto p-6">
      <div className="max-w-4xl mx-auto space-y-6">
        {/* Hero */}
        <div className="flex items-start justify-between gap-4 flex-wrap">
          <div className="flex items-center gap-3">
            <div className="w-11 h-11 rounded-xl overflow-hidden border shrink-0" style={{ borderColor: 'var(--border-default)' }}>
              <KokkaiIdeLogo className="w-full h-full block" />
            </div>
            <div>
              <h1 className="text-lg font-bold tracking-tight">
                国会・行政レビュー IDE — KokkaiIDE
              </h1>
              <p className="text-xs m-0 mt-0.5" style={{ color: 'var(--text-secondary)' }}>
                RSシステム行政事業レビュー・支出先再委託構造・国会会議録・質問主意書・財務省予算書を統合探索
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <button
              type="button"
              onClick={onOpenCommandPalette}
              className="h-8 px-3 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer hover:bg-white/5"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <Search className="w-3.5 h-3.5" style={{ color: 'var(--accent-primary)' }} />
              <span>コマンド / 検索</span>
              <kbd className="font-mono-ide text-[10px] opacity-70">⌘K</kbd>
            </button>
            <button
              type="button"
              onClick={onOpenAnalytics}
              className="h-8 px-3 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer hover:bg-white/5"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <BarChart3 className="w-3.5 h-3.5" style={{ color: 'var(--accent-budget)' }} />
              <span>分析ダッシュボード</span>
            </button>
            <button
              type="button"
              onClick={onOpenProblems}
              className="h-8 px-3 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer hover:bg-white/5"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <AlertTriangle className="w-3.5 h-3.5" style={{ color: 'var(--note-amber)' }} />
              <span>健全性 Linter</span>
            </button>
            <button
              type="button"
              onClick={onOpenAi}
              className="h-8 px-3 rounded-lg border text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer hover:bg-white/5"
              style={{
                backgroundColor: 'var(--accent-ai-bg)',
                borderColor: 'var(--accent-ai-border)',
                color: 'var(--accent-ai)',
              }}
            >
              <Sparkles className="w-3.5 h-3.5" />
              <span>AI 政策 RAG</span>
            </button>
          </div>
        </div>

        {/* Live Corpus Stats */}
        {stats && (
          <div className="grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-6 gap-2.5 font-mono-ide">
            {[
              { label: '行政事業', val: stats.counts.rs_projects, color: 'var(--accent-primary)' },
              { label: '支出明細', val: stats.counts.rs_expenditures, color: 'var(--accent-recipient)' },
              { label: '国会発言', val: stats.counts.diet_speeches, color: 'var(--accent-diet)' },
              { label: '質問主意書', val: stats.counts.diet_questions, color: 'var(--accent-question)' },
              { label: '予算書科目', val: stats.counts.mof_budgets, color: 'var(--accent-budget)' },
              { label: 'Linter 警告', val: stats.counts.diagnostics, color: 'var(--note-amber)' },
            ].map((card) => (
              <div
                key={card.label}
                className="p-2.5 rounded-lg border"
                style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
              >
                <div className="text-[10px] font-sans" style={{ color: 'var(--text-muted)' }}>
                  {card.label}
                </div>
                <div className="text-base font-bold mt-0.5" style={{ color: card.color }}>
                  {formatNumber(card.val)}
                </div>
              </div>
            ))}
          </div>
        )}

        {/* Quick-Open Real Data Cards */}
        {loading ? (
          <div className="py-10 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>収録データを読み込み中…</span>
          </div>
        ) : (
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
            {/* Top Budget RS Projects */}
            <div
              className="rounded-xl border overflow-hidden"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div
                className="px-3.5 py-2.5 border-b flex items-center justify-between text-xs font-semibold"
                style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
              >
                <span className="inline-flex items-center gap-1.5">
                  <FolderTree className="w-3.5 h-3.5" style={{ color: 'var(--accent-primary)' }} />
                  主要行政事業（予算規模順）
                </span>
                <button
                  type="button"
                  onClick={() =>
                    onNavigate({
                      kind: 'budgets',
                      id: `budgets-${fiscalYear || 'latest'}`,
                      title: '財務省予算書',
                      fiscalYear,
                    })
                  }
                  className="text-[10.5px] inline-flex items-center gap-1 hover:underline cursor-pointer"
                  style={{ color: 'var(--accent-budget)' }}
                >
                  <Wallet className="w-3 h-3" />
                  予算書を開く
                </button>
              </div>
              {topProjects.length === 0 ? (
                <div className="p-6 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                  行政事業データがありません
                </div>
              ) : (
                <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                  {topProjects.map((p) => (
                    <button
                      key={`${p.fiscal_year}:${p.project_id}`}
                      type="button"
                      onClick={(e) =>
                        onNavigate(
                          {
                            kind: 'project',
                            id: p.project_id,
                            title: p.project_name,
                            fiscalYear: p.fiscal_year,
                          },
                          e.metaKey || e.ctrlKey
                        )
                      }
                      className="w-full text-left px-3.5 py-2.5 hover:bg-white/5 cursor-pointer space-y-0.5"
                    >
                      <div className="flex items-center justify-between gap-2 text-xs">
                        <span className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                          {p.project_name}
                        </span>
                        <span className="font-mono-ide font-semibold shrink-0" style={{ color: 'var(--accent-budget)' }}>
                          {formatYen(p.total_budget)}
                        </span>
                      </div>
                      <div className="flex items-center justify-between text-[10.5px] font-mono-ide" style={{ color: 'var(--text-muted)' }}>
                        <span>
                          FY{p.fiscal_year} · {p.ministry}
                        </span>
                        <span>執行率 {formatRate(p.execution_rate)}</span>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </div>

            {/* Recent Diet Speeches */}
            <div
              className="rounded-xl border overflow-hidden"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div
                className="px-3.5 py-2.5 border-b flex items-center gap-1.5 text-xs font-semibold"
                style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
              >
                <Landmark className="w-3.5 h-3.5" style={{ color: 'var(--accent-diet)' }} />
                <span>最新の国会審議発言</span>
              </div>
              {recentSpeeches.length === 0 ? (
                <div className="p-6 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                  国会会議録データがありません
                </div>
              ) : (
                <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                  {recentSpeeches.map((s) => (
                    <button
                      key={s.speech_id}
                      type="button"
                      onClick={(e) =>
                        onNavigate(
                          {
                            kind: 'speech',
                            id: s.speech_id,
                            title: `${s.speaker} (${s.meeting_name})`,
                          },
                          e.metaKey || e.ctrlKey
                        )
                      }
                      className="w-full text-left px-3.5 py-2.5 hover:bg-white/5 cursor-pointer space-y-0.5"
                    >
                      <div className="flex items-center justify-between gap-2 text-xs">
                        <span className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                          {s.speaker}
                          {s.speaker_position ? ` (${s.speaker_position})` : ''}
                        </span>
                        <span className="font-mono-ide text-[10.5px] shrink-0" style={{ color: 'var(--text-muted)' }}>
                          {formatDateShort(s.meeting_date)}
                        </span>
                      </div>
                      <div className="text-[10.5px]" style={{ color: 'var(--accent-diet)' }}>
                        {s.house} 第{s.session_number}回 {s.meeting_name}
                        {s.speaker_group ? ` · ${s.speaker_group}` : ''}
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

export function EditorPane({
  paneId,
  pane,
  isFocused,
  fiscalYear,
  stats,
  onFocus,
  onSelectTab,
  onCloseTab,
  onUpdateTab,
  onGoBack,
  onGoForward,
  onCloseSplitPane,
  onNavigate,
  onSearchTerm,
  onQuickAddNote,
  onOpenCommandPalette,
  onOpenAnalytics,
  onOpenProblems,
  onOpenAi,
  onLoadedProjectDetail,
  onLoadedSpeechDetail,
  onLoadedRecipientDetail,
  onLoadedQuestionDetail,
}: EditorPaneProps) {
  const activeTab = pane.tabs.find((t) => t.tabId === pane.activeTabId) || null;

  return (
    <div
      onMouseDown={onFocus}
      className="flex-1 flex flex-col min-w-0 min-h-0 h-full overflow-hidden"
      style={{ backgroundColor: 'var(--bg-canvas)' }}
    >
      <TabBar
        tabs={pane.tabs}
        activeTabId={pane.activeTabId}
        isFocusedPane={isFocused}
        canGoBack={pane.historyIndex > 0}
        canGoForward={pane.historyIndex < pane.history.length - 1}
        onGoBack={onGoBack}
        onGoForward={onGoForward}
        onSelectTab={onSelectTab}
        onCloseTab={onCloseTab}
        onCloseSplitPane={onCloseSplitPane}
      />

      {!activeTab ? (
        <WelcomeDashboard
          fiscalYear={fiscalYear}
          stats={stats}
          onNavigate={(t, side) => onNavigate(t, paneId, side)}
          onOpenCommandPalette={onOpenCommandPalette}
          onOpenAnalytics={onOpenAnalytics}
          onOpenProblems={onOpenProblems}
          onOpenAi={onOpenAi}
        />
      ) : activeTab.kind === 'project' ? (
        <RsProjectViewer
          projectId={activeTab.id}
          fiscalYear={activeTab.fiscalYear ?? null}
          subMode={activeTab.subMode || 'overview'}
          highlightBlockId={activeTab.highlightBlockId}
          onChangeSubMode={(mode: ProjectSubMode) => onUpdateTab(activeTab.tabId, { subMode: mode })}
          onChangeFiscalYear={(fy: number) => onUpdateTab(activeTab.tabId, { fiscalYear: fy })}
          onLoadedDetail={(detail) => {
            onUpdateTab(activeTab.tabId, {
              title: detail.project.project_name,
              fiscalYear: detail.project.fiscal_year,
            });
            if (isFocused) onLoadedProjectDetail?.(detail);
          }}
          onQuickAddNote={(quote, line) =>
            onQuickAddNote(
              'project',
              activeTab.id,
              activeTab.title,
              activeTab.fiscalYear ?? null,
              quote,
              line
            )
          }
          onSearchTerm={onSearchTerm}
          onNavigate={(t, side) => onNavigate(t, paneId, side)}
        />
      ) : activeTab.kind === 'speech' ? (
        <SpeechViewer
          speechId={activeTab.id}
          onLoadedDetail={(detail) => {
            onUpdateTab(activeTab.tabId, {
              title: `${detail.speech.speaker || '発言'} (${detail.speech.meeting_name})`,
            });
            if (isFocused) onLoadedSpeechDetail?.(detail);
          }}
          onQuickAddNote={(quote, line) =>
            onQuickAddNote('speech', activeTab.id, activeTab.title, null, quote, line)
          }
          onSearchTerm={onSearchTerm}
          onNavigate={(t, side) => onNavigate(t, paneId, side)}
        />
      ) : activeTab.kind === 'meeting' ? (
        <MeetingViewer
          issueId={activeTab.id}
          onNavigate={(t, side) => onNavigate(t, paneId, side)}
        />
      ) : activeTab.kind === 'recipient' ? (
        <RecipientViewer
          corporateNumber={activeTab.id}
          fiscalYear={activeTab.fiscalYear ?? null}
          onLoadedDetail={(detail) => {
            onUpdateTab(activeTab.tabId, { title: detail.recipient_name });
            if (isFocused) onLoadedRecipientDetail?.(detail);
          }}
          onQuickAddNote={(quote, line) =>
            onQuickAddNote(
              'recipient',
              activeTab.id,
              activeTab.title,
              activeTab.fiscalYear ?? null,
              quote,
              line
            )
          }
          onNavigate={(t, side) => onNavigate(t, paneId, side)}
        />
      ) : activeTab.kind === 'question' ? (
        <QuestionViewer
          questionId={activeTab.id}
          onLoadedDetail={(detail) => {
            onUpdateTab(activeTab.tabId, { title: detail.question.title });
            if (isFocused) onLoadedQuestionDetail?.(detail);
          }}
          onQuickAddNote={(quote, line) =>
            onQuickAddNote('question', activeTab.id, activeTab.title, null, quote, line)
          }
          onNavigate={(t, side) => onNavigate(t, paneId, side)}
        />
      ) : (
        <BudgetViewer
          initialFiscalYear={activeTab.fiscalYear ?? fiscalYear}
          initialMinistry={activeTab.budgetMinistry}
          initialQuery={activeTab.budgetQuery}
        />
      )}
    </div>
  );
}
