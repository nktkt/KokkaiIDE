import { useState } from 'react';
import {
  AlertTriangle,
  Calendar,
  Check,
  ChevronDown,
  Columns2,
  FolderKanban,
  FolderPlus,
  Keyboard,
  Maximize2,
  Moon,
  PanelLeft,
  PanelRight,
  Pin,
  Search,
  Sparkles,
  Sun,
} from 'lucide-react';
import type { StatsResponse, ThemeMode, WorkspaceProject } from '../../types/api';
import { formatCompactCount } from '../../utils/format';
import { getNoteColorStyle, NOTE_COLORS, type NoteColor } from '../../utils/noteColors';
import { KokkaiIdeLogo } from './KokkaiIdeLogo';

interface TopBarProps {
  theme: ThemeMode;
  onToggleTheme: () => void;
  sidebarOpen: boolean;
  onToggleSidebar: () => void;
  inspectorOpen: boolean;
  onToggleInspector: () => void;
  aiOpen: boolean;
  onToggleAi: () => void;
  splitMode: boolean;
  onToggleSplit: () => void;
  problemsOpen: boolean;
  onToggleProblems: () => void;
  zenMode: boolean;
  onToggleZen: () => void;
  onOpenCommandPalette: () => void;
  onSubmitQuickSearch: (q: string) => void;
  onOpenShortcuts: () => void;
  fiscalYear: number | null;
  availableYears: number[];
  onChangeFiscalYear: (fy: number | null) => void;
  stats: StatsResponse | null;
  workspaceProjects: WorkspaceProject[];
  activeWorkspaceProject: WorkspaceProject | null;
  onSelectWorkspaceProject: (id: string) => void;
  onOpenProjectManager: (createNew?: boolean) => void;
}

export function TopBar({
  theme,
  onToggleTheme,
  sidebarOpen,
  onToggleSidebar,
  inspectorOpen,
  onToggleInspector,
  aiOpen,
  onToggleAi,
  splitMode,
  onToggleSplit,
  problemsOpen,
  onToggleProblems,
  zenMode,
  onToggleZen,
  onOpenCommandPalette,
  onSubmitQuickSearch,
  onOpenShortcuts,
  fiscalYear,
  availableYears,
  onChangeFiscalYear,
  stats,
  workspaceProjects,
  activeWorkspaceProject,
  onSelectWorkspaceProject,
  onOpenProjectManager,
}: TopBarProps) {
  const [projectMenuOpen, setProjectMenuOpen] = useState(false);
  const [quickQuery, setQuickQuery] = useState('');

  const activeColorStyle = getNoteColorStyle(
    activeWorkspaceProject && NOTE_COLORS.some((c) => c.id === activeWorkspaceProject.color)
      ? (activeWorkspaceProject.color as NoteColor)
      : 'sky'
  );

  const totalDiagnostics = stats?.counts.diagnostics ?? 0;
  const errorCount = stats?.diagnostics_by_severity?.error ?? 0;

  return (
    <header
      className="h-11 shrink-0 flex items-center justify-between px-2.5 gap-2 select-none border-b"
      style={{
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
    >
      {/* Left: Sidebar toggle + Logo + Workspace Project Pill + Fiscal Year */}
      <div className="flex items-center gap-1.5 shrink-0 min-w-0">
        <button
          type="button"
          onClick={onToggleSidebar}
          title="サイドバー切替 (⌘B)"
          className="p-1.5 rounded-md transition-colors cursor-pointer shrink-0"
          style={{
            color: sidebarOpen ? 'var(--text-primary)' : 'var(--text-muted)',
            backgroundColor: sidebarOpen ? 'var(--bg-hover)' : 'transparent',
          }}
        >
          <PanelLeft className="w-4 h-4" />
        </button>

        <div className="flex items-center gap-2 shrink-0">
          <div
            className="w-6 h-6 rounded-md overflow-hidden border shrink-0"
            style={{ borderColor: 'var(--border-default)' }}
          >
            <KokkaiIdeLogo className="w-full h-full block" />
          </div>
          <span
            className="text-[13px] font-semibold tracking-tight whitespace-nowrap hidden sm:inline"
            style={{ color: 'var(--text-primary)' }}
          >
            KokkaiIDE
          </span>
        </div>

        {/* Active Workspace Project Switcher */}
        <div className="relative shrink-0 ml-0.5">
          <button
            type="button"
            onClick={() => setProjectMenuOpen((v) => !v)}
            title="調査案件（ワークスペース）を切替・管理"
            className="h-7 px-2 rounded-md border flex items-center gap-1.5 text-xs transition-colors cursor-pointer max-w-[155px]"
            style={{
              backgroundColor: projectMenuOpen ? 'var(--bg-active)' : 'var(--bg-canvas)',
              borderColor: projectMenuOpen ? activeColorStyle.border : 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <span
              className="w-2 h-2 rounded-full shrink-0"
              style={{ backgroundColor: activeColorStyle.color }}
            />
            <span className="truncate font-medium">
              {activeWorkspaceProject?.name || '一般調査ノート'}
            </span>
            <ChevronDown className="w-3 h-3 shrink-0 opacity-70" />
          </button>

          {projectMenuOpen && (
            <>
              <div className="fixed inset-0 z-40" onClick={() => setProjectMenuOpen(false)} />
              <div
                className="absolute left-0 mt-1.5 w-64 rounded-xl border p-1.5 z-50 space-y-1"
                style={{
                  backgroundColor: 'var(--bg-elevated)',
                  borderColor: 'var(--border-default)',
                  boxShadow: 'var(--shadow-popover)',
                }}
              >
                <div
                  className="px-2 py-1 text-[10px] font-semibold uppercase tracking-wider"
                  style={{ color: 'var(--text-muted)' }}
                >
                  調査案件（ワークスペース）
                </div>
                <div className="max-h-56 overflow-y-auto space-y-0.5">
                  {workspaceProjects.map((p) => {
                    const pColor = getNoteColorStyle(
                      NOTE_COLORS.some((c) => c.id === p.color) ? (p.color as NoteColor) : 'sky'
                    );
                    const isCurrent = p.id === activeWorkspaceProject?.id;
                    return (
                      <button
                        key={p.id}
                        type="button"
                        onClick={() => {
                          onSelectWorkspaceProject(p.id);
                          setProjectMenuOpen(false);
                        }}
                        className="w-full text-left px-2 py-1.5 rounded-md flex items-center justify-between gap-2 text-xs cursor-pointer transition-colors hover:bg-white/5"
                        style={{
                          backgroundColor: isCurrent ? pColor.bg : 'transparent',
                          color: isCurrent ? 'var(--text-primary)' : 'var(--text-secondary)',
                        }}
                      >
                        <span className="flex items-center gap-1.5 min-w-0">
                          <span
                            className="w-2 h-2 rounded-full shrink-0"
                            style={{ backgroundColor: pColor.color }}
                          />
                          {p.pinned && (
                            <Pin className="w-2.5 h-2.5 shrink-0" style={{ color: pColor.color }} />
                          )}
                          <span className="truncate font-medium">{p.name}</span>
                        </span>
                        <span className="flex items-center gap-1.5 shrink-0 font-mono-ide text-[10px] opacity-75">
                          <span>{p.annotation_count}</span>
                          {isCurrent && <Check className="w-3 h-3" style={{ color: pColor.color }} />}
                        </span>
                      </button>
                    );
                  })}
                </div>

                <div
                  className="pt-1 mt-1 border-t space-y-0.5"
                  style={{ borderColor: 'var(--border-subtle)' }}
                >
                  <button
                    type="button"
                    onClick={() => {
                      setProjectMenuOpen(false);
                      onOpenProjectManager(true);
                    }}
                    className="w-full text-left px-2 py-1.5 rounded-md flex items-center gap-2 text-xs cursor-pointer hover:bg-white/5"
                    style={{ color: 'var(--accent-primary)' }}
                  >
                    <FolderPlus className="w-3.5 h-3.5" />
                    <span className="font-medium">新規案件を作成…</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setProjectMenuOpen(false);
                      onOpenProjectManager(false);
                    }}
                    className="w-full text-left px-2 py-1.5 rounded-md flex items-center gap-2 text-xs cursor-pointer hover:bg-white/5"
                    style={{ color: 'var(--text-secondary)' }}
                  >
                    <FolderKanban className="w-3.5 h-3.5" />
                    <span>案件管理を開く…</span>
                  </button>
                </div>
              </div>
            </>
          )}
        </div>

        {/* Fiscal Year Selector */}
        <div
          className="h-7 px-2 rounded-md border flex items-center gap-1 text-xs shrink-0"
          style={{
            backgroundColor: 'var(--bg-canvas)',
            borderColor: 'var(--border-default)',
            color: 'var(--text-secondary)',
          }}
          title="対象年度（RS行政事業レビュー・予算書・分析）"
        >
          <Calendar className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-budget)' }} />
          <select
            aria-label="対象年度"
            value={fiscalYear ?? ''}
            onChange={(e) => {
              const v = e.target.value;
              onChangeFiscalYear(v ? Number(v) : null);
            }}
            className="bg-transparent text-xs font-mono-ide font-medium outline-none cursor-pointer pr-1"
            style={{ color: 'var(--text-primary)' }}
          >
            {availableYears.length === 0 ? (
              <option value="">最新年度</option>
            ) : (
              <>
                {availableYears.map((fy) => (
                  <option key={fy} value={fy} style={{ backgroundColor: 'var(--bg-elevated)' }}>
                    FY{fy}
                  </option>
                ))}
                <option value="" style={{ backgroundColor: 'var(--bg-elevated)' }}>
                  全年度
                </option>
              </>
            )}
          </select>
        </div>
      </div>

      {/* Center: Global PGroonga Quick Search + Command Palette Trigger */}
      <div className="flex-1 max-w-xl mx-1 flex items-center gap-1.5 min-w-[140px]">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            onSubmitQuickSearch(quickQuery.trim());
          }}
          className="flex-1 h-7 px-2.5 rounded-md border flex items-center gap-2 min-w-0"
          style={{
            backgroundColor: 'var(--bg-input)',
            borderColor: 'var(--border-default)',
          }}
        >
          <Search className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--text-muted)' }} />
          <input
            type="text"
            value={quickQuery}
            onChange={(e) => setQuickQuery(e.target.value)}
            placeholder="PGroonga 横断検索（事業・国会発言・法人・質問主意書・予算書）… Enter"
            className="flex-1 bg-transparent text-xs outline-none min-w-0"
            style={{ color: 'var(--text-primary)' }}
          />
          <kbd
            className="hidden md:inline font-mono-ide text-[10px] px-1 py-0.2 rounded border shrink-0"
            style={{
              backgroundColor: 'var(--bg-surface)',
              borderColor: 'var(--border-subtle)',
              color: 'var(--text-muted)',
            }}
          >
            ⌘⇧F
          </kbd>
        </form>

        <button
          type="button"
          onClick={onOpenCommandPalette}
          title="コマンドパレットを開く (⌘K)"
          className="h-7 px-2 rounded-md border flex items-center gap-1 text-xs transition-colors cursor-pointer shrink-0"
          style={{
            backgroundColor: 'var(--bg-canvas)',
            borderColor: 'var(--border-default)',
            color: 'var(--text-secondary)',
          }}
        >
          <span className="hidden lg:inline text-[11px]">コマンド</span>
          <kbd
            className="font-mono-ide text-[10px] px-1 py-0.2 rounded border"
            style={{
              backgroundColor: 'var(--bg-surface)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            ⌘K
          </kbd>
        </button>
      </div>

      {/* Right: Layout, Linter, AI, Inspector, Zen, Shortcuts, Theme */}
      <div className="flex items-center gap-1 shrink-0">
        <button
          type="button"
          onClick={onToggleSplit}
          title="分割ビュー切替 (⌘\)"
          className="h-7 px-2 rounded-md border flex items-center gap-1 text-xs transition-colors cursor-pointer"
          style={{
            backgroundColor: splitMode ? 'var(--accent-ref-bg)' : 'transparent',
            borderColor: splitMode ? 'var(--accent-ref-border)' : 'transparent',
            color: splitMode ? 'var(--accent-ref)' : 'var(--text-secondary)',
          }}
        >
          <Columns2 className="w-3.5 h-3.5" />
          <span className="hidden xl:inline">分割</span>
        </button>

        <button
          type="button"
          onClick={onToggleProblems}
          title="財政・行政健全性 Linter / 問題パネル (⌘J)"
          className="h-7 px-2 rounded-md border flex items-center gap-1 text-xs transition-colors cursor-pointer"
          style={{
            backgroundColor: problemsOpen
              ? 'var(--note-amber-bg)'
              : errorCount > 0
                ? 'var(--note-rose-bg)'
                : 'transparent',
            borderColor: problemsOpen
              ? 'var(--note-amber-border)'
              : errorCount > 0
                ? 'var(--note-rose-border)'
                : 'transparent',
            color:
              errorCount > 0
                ? 'var(--note-rose)'
                : problemsOpen
                  ? 'var(--note-amber)'
                  : 'var(--text-secondary)',
          }}
        >
          <AlertTriangle className="w-3.5 h-3.5" />
          {totalDiagnostics > 0 && (
            <span className="font-mono-ide text-[10.5px] font-semibold">
              {formatCompactCount(totalDiagnostics)}
            </span>
          )}
        </button>

        <button
          type="button"
          onClick={onToggleAi}
          aria-pressed={aiOpen}
          title="AI 政策・答弁 RAG アシスタント (⌘I)"
          className="h-7 px-2.5 rounded-md border flex items-center gap-1.5 text-xs font-semibold transition-colors cursor-pointer whitespace-nowrap"
          style={{
            backgroundColor: aiOpen ? 'var(--accent-ai-bg)' : 'transparent',
            borderColor: aiOpen ? 'var(--accent-ai-border)' : 'var(--border-default)',
            color: aiOpen ? 'var(--accent-ai)' : 'var(--text-secondary)',
          }}
        >
          <Sparkles className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-ai)' }} />
          <span>AI</span>
        </button>

        <button
          type="button"
          onClick={onToggleInspector}
          title="右インスペクタ切替"
          className="p-1.5 rounded-md transition-colors cursor-pointer"
          style={{
            color: inspectorOpen ? 'var(--text-primary)' : 'var(--text-muted)',
            backgroundColor: inspectorOpen ? 'var(--bg-hover)' : 'transparent',
          }}
        >
          <PanelRight className="w-4 h-4" />
        </button>

        <div className="w-px h-4 mx-0.5" style={{ backgroundColor: 'var(--border-default)' }} />

        <button
          type="button"
          onClick={onToggleZen}
          title="Zen 集中モード切替 (⌘⇧Z)"
          className="p-1.5 rounded-md transition-colors cursor-pointer hidden md:inline-flex"
          style={{
            color: zenMode ? 'var(--accent-primary)' : 'var(--text-secondary)',
            backgroundColor: zenMode ? 'var(--accent-ref-bg)' : 'transparent',
          }}
        >
          <Maximize2 className="w-3.5 h-3.5" />
        </button>

        <button
          type="button"
          onClick={onOpenShortcuts}
          title="キーボードショートカット一覧 (⌘/)"
          className="p-1.5 rounded-md transition-colors cursor-pointer hidden sm:inline-flex"
          style={{ color: 'var(--text-secondary)' }}
        >
          <Keyboard className="w-4 h-4" />
        </button>

        <button
          type="button"
          onClick={onToggleTheme}
          title={theme === 'dark' ? 'ライト（白書紙面）テーマへ切替' : 'ダーク IDE テーマへ切替'}
          className="p-1.5 rounded-md transition-colors cursor-pointer"
          style={{ color: 'var(--text-secondary)' }}
        >
          {theme === 'dark' ? <Sun className="w-4 h-4" /> : <Moon className="w-4 h-4" />}
        </button>
      </div>
    </header>
  );
}
