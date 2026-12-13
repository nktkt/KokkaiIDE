import {
  AlertTriangle,
  Building2,
  Database,
  FileQuestion,
  FolderTree,
  Keyboard,
  Landmark,
  Loader2,
  Wallet,
} from 'lucide-react';
import type { EditorTab, HealthResponse, StatsResponse } from '../../types/api';
import { formatNumber } from '../../utils/format';

interface StatusBarProps {
  health: HealthResponse | null;
  stats: StatsResponse | null;
  activeTab: EditorTab | null;
  fiscalYear: number | null;
  problemsOpen: boolean;
  onToggleProblems: () => void;
  onOpenShortcuts: () => void;
}

export function StatusBar({
  health,
  stats,
  activeTab,
  fiscalYear,
  problemsOpen,
  onToggleProblems,
  onOpenShortcuts,
}: StatusBarProps) {
  const errCount = stats?.diagnostics_by_severity?.error ?? 0;
  const warnCount = stats?.diagnostics_by_severity?.warning ?? 0;
  const totalDiag = stats?.counts.diagnostics ?? 0;

  const renderTabBadge = () => {
    if (!activeTab) {
      return (
        <span
          className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium"
          style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-secondary)' }}
        >
          <span>{fiscalYear ? `FY${fiscalYear}` : '全年度'}</span>
        </span>
      );
    }

    switch (activeTab.kind) {
      case 'project':
        return (
          <span
            className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium"
            style={{ backgroundColor: 'var(--accent-ref-bg)', color: 'var(--accent-ref)' }}
          >
            <FolderTree className="w-3 h-3" />
            <span>
              RS {activeTab.fiscalYear ? `FY${activeTab.fiscalYear}` : ''} #{activeTab.id}
            </span>
          </span>
        );
      case 'speech':
      case 'meeting':
        return (
          <span
            className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium"
            style={{ backgroundColor: 'var(--accent-diet-bg)', color: 'var(--accent-diet)' }}
          >
            <Landmark className="w-3 h-3" />
            <span>{activeTab.kind === 'meeting' ? '会議録' : '国会発言'}</span>
          </span>
        );
      case 'recipient':
        return (
          <span
            className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium"
            style={{
              backgroundColor: 'var(--accent-recipient-bg)',
              color: 'var(--accent-recipient)',
            }}
          >
            <Building2 className="w-3 h-3" />
            <span>法人番号 {activeTab.id}</span>
          </span>
        );
      case 'question':
        return (
          <span
            className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium"
            style={{
              backgroundColor: 'var(--accent-question-bg)',
              color: 'var(--accent-question)',
            }}
          >
            <FileQuestion className="w-3 h-3" />
            <span>質問主意書</span>
          </span>
        );
      case 'budgets':
        return (
          <span
            className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] font-medium"
            style={{ backgroundColor: 'var(--accent-budget-bg)', color: 'var(--accent-budget)' }}
          >
            <Wallet className="w-3 h-3" />
            <span>財務省予算書</span>
          </span>
        );
    }
  };

  return (
    <footer
      className="h-6 shrink-0 px-3 border-t flex items-center justify-between text-[11px] select-none font-mono-ide"
      style={{
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
        color: 'var(--text-secondary)',
      }}
    >
      {/* Left: Active Tab + Problem Panel toggle */}
      <div className="flex items-center gap-2.5 min-w-0">
        {renderTabBadge()}

        {activeTab && (
          <span className="truncate hidden sm:inline" style={{ color: 'var(--text-muted)' }}>
            {activeTab.title}
          </span>
        )}

        <button
          type="button"
          onClick={onToggleProblems}
          title="財政・行政健全性 Linter（問題パネル）を開く (⌘J)"
          className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10.5px] font-medium shrink-0 cursor-pointer transition-colors"
          style={{
            backgroundColor: problemsOpen
              ? 'var(--note-amber-bg)'
              : errCount > 0
                ? 'var(--note-rose-bg)'
                : 'transparent',
            color:
              errCount > 0
                ? 'var(--note-rose)'
                : warnCount > 0 || problemsOpen
                  ? 'var(--note-amber)'
                  : 'var(--text-secondary)',
          }}
        >
          <AlertTriangle className="w-3 h-3" />
          <span>Linter</span>
          <span className="font-semibold">{formatNumber(totalDiag)}</span>
          {errCount > 0 && <span className="hidden md:inline">({errCount} err)</span>}
        </button>
      </div>

      {/* Right: Corpus Counts & PGroonga Health */}
      <div className="flex items-center gap-3 shrink-0">
        {stats && (
          <div className="hidden lg:flex items-center gap-3 text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
            <span>事業 {formatNumber(stats.counts.rs_projects)}</span>
            <span>支出 {formatNumber(stats.counts.rs_expenditures)}</span>
            <span>発言 {formatNumber(stats.counts.diet_speeches)}</span>
            {stats.counts.diet_questions > 0 && (
              <span>主意書 {formatNumber(stats.counts.diet_questions)}</span>
            )}
            <span>相互参照 {formatNumber(stats.counts.cross_references)}</span>
          </div>
        )}

        <span
          className="inline-flex items-center gap-1"
          style={{
            color: health?.database.connected
              ? 'var(--diff-add-text)'
              : health
                ? 'var(--note-rose)'
                : 'var(--accent-def)',
          }}
          title={
            health?.database.connected
              ? `PostgreSQL 接続済 · PGroonga ${health.database.pgroonga_version || ''}`
              : 'バックエンド接続待機中 (:8010)'
          }
        >
          {health ? (
            <Database className="w-3 h-3" />
          ) : (
            <Loader2 className="w-3 h-3 animate-spin" />
          )}
          <span className="hidden sm:inline">
            {health?.database.pgroonga
              ? `PGroonga ${health.database.pgroonga_version || '4'}`
              : health
                ? 'DB Offline'
                : 'Connecting…'}
          </span>
        </span>

        <button
          type="button"
          onClick={onOpenShortcuts}
          title="キーボードショートカット一覧 (⌘/)"
          className="inline-flex items-center gap-1 hover:opacity-80 cursor-pointer"
          style={{ color: 'var(--text-muted)' }}
        >
          <Keyboard className="w-3 h-3" />
          <span className="hidden xl:inline">⌘/</span>
        </button>
      </div>
    </footer>
  );
}
