import { useCallback, useEffect, useMemo, useState } from 'react';
import { Minimize2 } from 'lucide-react';
import { api } from './api/client';
import { AssistantPanel } from './components/assistant/AssistantPanel';
import { EditorWorkspace } from './components/editor/EditorWorkspace';
import { ActivityBar } from './components/ide/ActivityBar';
import { ProblemsDrawer } from './components/ide/ProblemsDrawer';
import { StatusBar } from './components/ide/StatusBar';
import { TopBar } from './components/ide/TopBar';
import {
  InspectorPanel,
  type PendingNoteDraft,
} from './components/inspector/InspectorPanel';
import { CommandPalette } from './components/modals/CommandPalette';
import { KeyboardShortcutsModal } from './components/modals/KeyboardShortcutsModal';
import { ProjectManagerModal } from './components/modals/ProjectManagerModal';
import { Sidebar } from './components/sidebar/Sidebar';
import { AnalyticsView } from './components/workbench/AnalyticsView';
import { useKeyboardShortcuts } from './hooks/useKeyboardShortcuts';
import { useResizable } from './hooks/useResizable';
import { useTheme } from './hooks/useTheme';
import type {
  ActivityTab,
  EditorTab,
  HealthResponse,
  NavTarget,
  PaneState,
  ProjectDetailResponse,
  QuestionDetailResponse,
  RecipientDetailResponse,
  SpeechDetailResponse,
  StatsResponse,
  WorkbenchMode,
  WorkspaceProject,
} from './types/api';

function makeEmptyPane(): PaneState {
  return { tabs: [], activeTabId: null, history: [], historyIndex: -1 };
}

function makeTabId(target: NavTarget): string {
  if (target.kind === 'budgets') return `budgets::${target.id}`;
  return `${target.kind}::${target.id}`;
}

function isSameTarget(a: NavTarget | undefined, b: NavTarget): boolean {
  if (!a) return false;
  return a.kind === b.kind && a.id === b.id && (a.fiscalYear ?? null) === (b.fiscalYear ?? null);
}

function openTargetInPane(
  pane: PaneState,
  target: NavTarget,
  recordHistory = true
): PaneState {
  const tabId = makeTabId(target);
  const existing = pane.tabs.find((t) => t.tabId === tabId);

  const nextTab: EditorTab = existing
    ? {
        ...existing,
        title: target.title || existing.title,
        subtitle: target.subtitle !== undefined ? target.subtitle : existing.subtitle,
        fiscalYear: target.fiscalYear !== undefined ? target.fiscalYear : existing.fiscalYear,
        subMode: target.subMode || existing.subMode,
        highlightBlockId:
          target.highlightBlockId !== undefined
            ? target.highlightBlockId
            : existing.highlightBlockId,
        budgetMinistry:
          target.budgetMinistry !== undefined ? target.budgetMinistry : existing.budgetMinistry,
        budgetQuery:
          target.budgetQuery !== undefined ? target.budgetQuery : existing.budgetQuery,
      }
    : {
        tabId,
        kind: target.kind,
        id: target.id,
        title: target.title || target.id,
        subtitle: target.subtitle,
        fiscalYear: target.fiscalYear ?? null,
        subMode: target.subMode || 'overview',
        highlightBlockId: target.highlightBlockId ?? null,
        budgetMinistry: target.budgetMinistry ?? null,
        budgetQuery: target.budgetQuery ?? null,
      };

  const tabs = existing
    ? pane.tabs.map((t) => (t.tabId === tabId ? nextTab : t))
    : [...pane.tabs, nextTab];

  if (!recordHistory) {
    return { ...pane, tabs, activeTabId: tabId };
  }

  const trimmed = pane.history.slice(0, pane.historyIndex + 1);
  const last = trimmed[trimmed.length - 1];
  const history = isSameTarget(last, target) ? trimmed : [...trimmed, target];
  return {
    tabs,
    activeTabId: tabId,
    history,
    historyIndex: history.length - 1,
  };
}

export default function App() {
  const { theme, toggleTheme } = useTheme();

  // Global server metadata
  const [health, setHealth] = useState<HealthResponse | null>(null);
  const [stats, setStats] = useState<StatsResponse | null>(null);
  const [fiscalYear, setFiscalYear] = useState<number | null>(null);

  // Workspace projects
  const [workspaceProjects, setWorkspaceProjects] = useState<WorkspaceProject[]>([]);
  const [activeWorkspaceProjectId, setActiveWorkspaceProjectId] = useState<string>('default');
  const [annotationsRefreshSignal, setAnnotationsRefreshSignal] = useState(0);

  // IDE Layout state
  const [sidebarOpen, setSidebarOpen] = useState(true);
  const [activityTab, setActivityTab] = useState<ActivityTab>('projects');
  const [workbenchMode, setWorkbenchMode] = useState<WorkbenchMode>('editor');
  const [inspectorOpen, setInspectorOpen] = useState(true);
  const [aiOpen, setAiOpen] = useState(false);
  const [problemsOpen, setProblemsOpen] = useState(false);
  const [problemsHeight, setProblemsHeight] = useState(250);
  const [problemsRuleFilter, setProblemsRuleFilter] = useState<string | null>(null);
  const [problemsRuleSignal, setProblemsRuleSignal] = useState(0);
  const [splitMode, setSplitMode] = useState(false);
  const [focusedPane, setFocusedPane] = useState<'left' | 'right'>('left');
  const [zenMode, setZenMode] = useState(false);

  // Modals & triggers
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [projectManagerOpen, setProjectManagerOpen] = useState(false);
  const [projectManagerCreate, setProjectManagerCreate] = useState(false);
  const [searchFocusTrigger, setSearchFocusTrigger] = useState(0);
  const [externalSearchQuery, setExternalSearchQuery] = useState<string | null>(null);
  const [externalSearchSignal, setExternalSearchSignal] = useState(0);
  const [historyRefreshSignal, setHistoryRefreshSignal] = useState(0);

  // Editor Panes
  const [leftPane, setLeftPane] = useState<PaneState>(makeEmptyPane);
  const [rightPane, setRightPane] = useState<PaneState>(makeEmptyPane);

  // Contextual loaded details for Right Inspector
  const [activeProjectDetail, setActiveProjectDetail] = useState<ProjectDetailResponse | null>(null);
  const [activeSpeechDetail, setActiveSpeechDetail] = useState<SpeechDetailResponse | null>(null);
  const [activeRecipientDetail, setActiveRecipientDetail] =
    useState<RecipientDetailResponse | null>(null);
  const [activeQuestionDetail, setActiveQuestionDetail] =
    useState<QuestionDetailResponse | null>(null);
  const [pendingNoteDraft, setPendingNoteDraft] = useState<PendingNoteDraft | null>(null);

  // Resizable panels
  const leftResize = useResizable({
    initialWidth: 310,
    minWidth: 230,
    maxWidth: 480,
    direction: 'left',
  });
  const rightResize = useResizable({
    initialWidth: 320,
    minWidth: 250,
    maxWidth: 500,
    direction: 'right',
  });
  const aiResize = useResizable({
    initialWidth: 400,
    minWidth: 330,
    maxWidth: 580,
    direction: 'right',
  });

  // Load initial health, stats, workspace projects & preferences
  const refreshWorkspaceProjects = useCallback(() => {
    api
      .getWorkspaceProjects(false)
      .then((res) => setWorkspaceProjects(res.projects))
      .catch(() => {});
  }, []);

  useEffect(() => {
    let active = true;
    const poll = () => {
      api
        .getHealth()
        .then((res) => {
          if (active) setHealth(res);
        })
        .catch(() => {
          if (active) setTimeout(poll, 4000);
        });
    };
    poll();

    api
      .getStats()
      .then((res) => {
        if (!active) return;
        setStats(res);
        setFiscalYear((prev) => (prev === null ? res.latest_fiscal_year : prev));
      })
      .catch(() => {});

    api
      .getPreferences()
      .then((res) => {
        if (!active) return;
        if (res.prefs.active_workspace_project_id) {
          setActiveWorkspaceProjectId(res.prefs.active_workspace_project_id);
        }
      })
      .catch(() => {});

    refreshWorkspaceProjects();
    return () => {
      active = false;
    };
  }, [refreshWorkspaceProjects]);

  const activeWorkspaceProject = useMemo(
    () => workspaceProjects.find((p) => p.id === activeWorkspaceProjectId) || null,
    [workspaceProjects, activeWorkspaceProjectId]
  );

  const activePane = focusedPane === 'right' && splitMode ? rightPane : leftPane;
  const activeEditorTab = useMemo(
    () => activePane.tabs.find((t) => t.tabId === activePane.activeTabId) || null,
    [activePane]
  );

  const setPane = useCallback(
    (pane: 'left' | 'right', updater: (prev: PaneState) => PaneState) => {
      if (pane === 'left') setLeftPane(updater);
      else setRightPane(updater);
    },
    []
  );

  const logHistory = useCallback(
    (payload: Parameters<typeof api.recordHistory>[0]) => {
      api
        .recordHistory(payload)
        .then(() => setHistoryRefreshSignal((n) => n + 1))
        .catch(() => {});
    },
    []
  );

  const handleNavigate = useCallback(
    (
      target: NavTarget,
      fromPane: 'left' | 'right' = focusedPane,
      toSide = false
    ) => {
      setWorkbenchMode('editor');
      if (toSide) {
        const dest: 'left' | 'right' = fromPane === 'left' ? 'right' : 'left';
        if (dest === 'right') setSplitMode(true);
        setPane(dest, (p) => openTargetInPane(p, target, true));
        setFocusedPane(dest);
      } else {
        const dest: 'left' | 'right' =
          fromPane === 'right' && !splitMode ? 'left' : fromPane;
        setPane(dest, (p) => openTargetInPane(p, target, true));
        setFocusedPane(dest);
      }

      logHistory({
        kind: 'view',
        title: target.title || `${target.kind} #${target.id}`,
        target_type: target.kind,
        target_id: target.id,
        fiscal_year: target.fiscalYear ?? null,
      });
    },
    [focusedPane, splitMode, setPane, logHistory]
  );

  const handleSelectTab = useCallback(
    (pane: 'left' | 'right', tabId: string) => {
      setWorkbenchMode('editor');
      setFocusedPane(pane);
      setPane(pane, (p) => ({ ...p, activeTabId: tabId }));
    },
    [setPane]
  );

  const handleCloseTab = useCallback(
    (pane: 'left' | 'right', tabId: string) => {
      setPane(pane, (p) => {
        const idx = p.tabs.findIndex((t) => t.tabId === tabId);
        if (idx === -1) return p;
        const nextTabs = p.tabs.filter((t) => t.tabId !== tabId);
        let nextActive = p.activeTabId;
        if (p.activeTabId === tabId) {
          nextActive = nextTabs[Math.min(idx, nextTabs.length - 1)]?.tabId ?? null;
        }
        return { ...p, tabs: nextTabs, activeTabId: nextActive };
      });
    },
    [setPane]
  );

  const handleUpdateTab = useCallback(
    (pane: 'left' | 'right', tabId: string, patch: Partial<EditorTab>) => {
      setPane(pane, (p) => ({
        ...p,
        tabs: p.tabs.map((t) => (t.tabId === tabId ? { ...t, ...patch } : t)),
      }));
    },
    [setPane]
  );

  const handleGoBack = useCallback(
    (pane: 'left' | 'right') => {
      setPane(pane, (p) => {
        if (p.historyIndex <= 0) return p;
        const nextIdx = p.historyIndex - 1;
        const updated = openTargetInPane(p, p.history[nextIdx], false);
        return { ...updated, historyIndex: nextIdx };
      });
    },
    [setPane]
  );

  const handleGoForward = useCallback(
    (pane: 'left' | 'right') => {
      setPane(pane, (p) => {
        if (p.historyIndex >= p.history.length - 1) return p;
        const nextIdx = p.historyIndex + 1;
        const updated = openTargetInPane(p, p.history[nextIdx], false);
        return { ...updated, historyIndex: nextIdx };
      });
    },
    [setPane]
  );

  const handleToggleSplit = useCallback(() => {
    setSplitMode((prev) => {
      if (!prev) {
        if (rightPane.tabs.length === 0 && activeEditorTab) {
          const seed: NavTarget = {
            kind: activeEditorTab.kind,
            id: activeEditorTab.id,
            title: activeEditorTab.title,
            fiscalYear: activeEditorTab.fiscalYear,
            subMode: activeEditorTab.subMode,
          };
          setRightPane((rp) => openTargetInPane(rp, seed, true));
        }
        return true;
      }
      setFocusedPane('left');
      return false;
    });
  }, [rightPane.tabs.length, activeEditorTab]);

  const handleSelectActivityTab = useCallback(
    (tab: ActivityTab) => {
      if (sidebarOpen && activityTab === tab) {
        setSidebarOpen(false);
      } else {
        setActivityTab(tab);
        setSidebarOpen(true);
        if (tab === 'search') setSearchFocusTrigger((n) => n + 1);
        if (tab === 'history') setHistoryRefreshSignal((n) => n + 1);
      }
    },
    [sidebarOpen, activityTab]
  );

  const handleOpenSearchWithQuery = useCallback((q: string) => {
    setActivityTab('search');
    setSidebarOpen(true);
    setExternalSearchQuery(q);
    setExternalSearchSignal((n) => n + 1);
    setSearchFocusTrigger((n) => n + 1);
  }, []);

  const handleOpenBudgetsTab = useCallback(() => {
    handleNavigate(
      {
        kind: 'budgets',
        id: `mof-${fiscalYear || 'latest'}`,
        title: `財務省予算書${fiscalYear ? ` FY${fiscalYear}` : ''}`,
        fiscalYear,
      },
      focusedPane,
      false
    );
  }, [fiscalYear, focusedPane, handleNavigate]);

  const handleToggleAi = useCallback(() => {
    setAiOpen((prev) => {
      const next = !prev;
      if (next) {
        setInspectorOpen(false);
        setWorkbenchMode('editor');
      }
      return next;
    });
  }, []);

  const handleToggleInspector = useCallback(() => {
    setInspectorOpen((prev) => {
      const next = !prev;
      if (next) setAiOpen(false);
      return next;
    });
  }, []);

  const handleSelectWorkspaceProject = useCallback((id: string) => {
    setActiveWorkspaceProjectId(id);
    api.updatePreferences({ active_workspace_project_id: id }).catch(() => {});
  }, []);

  const handleQuickAddNote = useCallback(
    (
      targetType: string,
      targetId: string,
      targetTitle: string,
      fy: number | null,
      quoteText: string,
      anchorLine: number
    ) => {
      setAiOpen(false);
      setInspectorOpen(true);
      setPendingNoteDraft({
        nonce: Date.now(),
        targetType,
        targetId,
        targetTitle,
        fiscalYear: fy,
        quoteText,
        anchorLine,
      });
    },
    []
  );

  const shortcutHandlers = useMemo(
    () => ({
      onCommandPalette: () => setCommandPaletteOpen((v) => !v),
      onGlobalSearch: () => {
        setActivityTab('search');
        setSidebarOpen(true);
        setSearchFocusTrigger((n) => n + 1);
      },
      onBack: () => handleGoBack(focusedPane),
      onForward: () => handleGoForward(focusedPane),
      onEscape: () => {
        if (commandPaletteOpen) setCommandPaletteOpen(false);
        else if (shortcutsOpen) setShortcutsOpen(false);
        else if (projectManagerOpen) setProjectManagerOpen(false);
        else if (zenMode) setZenMode(false);
      },
      onToggleSidebar: () => setSidebarOpen((v) => !v),
      onToggleInspector: handleToggleInspector,
      onToggleAi: handleToggleAi,
      onToggleSplit: handleToggleSplit,
      onToggleProblems: () => setProblemsOpen((v) => !v),
      onToggleZen: () => setZenMode((v) => !v),
      onOpenShortcuts: () => setShortcutsOpen((v) => !v),
    }),
    [
      focusedPane,
      commandPaletteOpen,
      shortcutsOpen,
      projectManagerOpen,
      zenMode,
      handleGoBack,
      handleGoForward,
      handleToggleInspector,
      handleToggleAi,
      handleToggleSplit,
    ]
  );

  useKeyboardShortcuts(shortcutHandlers);

  return (
    <div
      className="h-full w-full flex flex-col overflow-hidden"
      style={{ backgroundColor: 'var(--bg-canvas)', color: 'var(--text-primary)' }}
    >
      {/* Top Bar */}
      {!zenMode && (
        <TopBar
          theme={theme}
          onToggleTheme={toggleTheme}
          sidebarOpen={sidebarOpen}
          onToggleSidebar={() => setSidebarOpen((v) => !v)}
          inspectorOpen={inspectorOpen}
          onToggleInspector={handleToggleInspector}
          aiOpen={aiOpen}
          onToggleAi={handleToggleAi}
          splitMode={splitMode}
          onToggleSplit={handleToggleSplit}
          problemsOpen={problemsOpen}
          onToggleProblems={() => setProblemsOpen((v) => !v)}
          zenMode={zenMode}
          onToggleZen={() => setZenMode((v) => !v)}
          onOpenCommandPalette={() => setCommandPaletteOpen(true)}
          onSubmitQuickSearch={(q) => handleOpenSearchWithQuery(q)}
          onOpenShortcuts={() => setShortcutsOpen(true)}
          fiscalYear={fiscalYear}
          availableYears={stats?.fiscal_years || []}
          onChangeFiscalYear={setFiscalYear}
          stats={stats}
          workspaceProjects={workspaceProjects}
          activeWorkspaceProject={activeWorkspaceProject}
          onSelectWorkspaceProject={handleSelectWorkspaceProject}
          onOpenProjectManager={(createNew) => {
            setProjectManagerCreate(Boolean(createNew));
            setProjectManagerOpen(true);
          }}
        />
      )}

      {/* Floating Exit Zen Pill */}
      {zenMode && (
        <button
          type="button"
          onClick={() => setZenMode(false)}
          className="fixed top-3 right-3 z-40 h-7 px-2.5 rounded-full border text-xs inline-flex items-center gap-1.5 cursor-pointer shadow-lg"
          style={{
            backgroundColor: 'var(--bg-elevated)',
            borderColor: 'var(--border-default)',
            color: 'var(--text-primary)',
          }}
        >
          <Minimize2 className="w-3.5 h-3.5" />
          <span>Zen 終了 (Esc)</span>
        </button>
      )}

      {/* Main Workbench Area */}
      <div className="flex-1 flex min-h-0 overflow-hidden">
        {!zenMode && (
          <ActivityBar
            activeTab={activityTab}
            sidebarOpen={sidebarOpen}
            workbenchMode={workbenchMode}
            stats={stats}
            annotationCount={activeWorkspaceProject?.annotation_count ?? 0}
            onSelectTab={handleSelectActivityTab}
            onOpenAnalytics={() =>
              setWorkbenchMode((m) => (m === 'analytics' ? 'editor' : 'analytics'))
            }
            onOpenBudgetsTab={handleOpenBudgetsTab}
          />
        )}

        {!zenMode && sidebarOpen && (
          <>
            <Sidebar
              open={sidebarOpen}
              width={leftResize.width}
              activeTab={activityTab}
              fiscalYear={fiscalYear}
              ministries={stats?.ministries || []}
              activeEditorTab={activeEditorTab}
              searchFocusTrigger={searchFocusTrigger}
              externalSearchQuery={externalSearchQuery}
              externalSearchSignal={externalSearchSignal}
              historyRefreshSignal={historyRefreshSignal}
              workspaceProjects={workspaceProjects}
              activeWorkspaceProjectId={activeWorkspaceProjectId}
              annotationsRefreshSignal={annotationsRefreshSignal}
              onSelectWorkspaceProject={handleSelectWorkspaceProject}
              onOpenProjectManager={(createNew) => {
                setProjectManagerCreate(Boolean(createNew));
                setProjectManagerOpen(true);
              }}
              onAnnotationsChanged={() => {
                setAnnotationsRefreshSignal((n) => n + 1);
                refreshWorkspaceProjects();
              }}
              onSearchExecuted={(q) =>
                logHistory({ kind: 'search', title: `検索: ${q}`, query_text: q })
              }
              onReRunSearch={handleOpenSearchWithQuery}
              onNavigate={(target, toSide) => handleNavigate(target, focusedPane, toSide)}
            />
            <div
              onMouseDown={leftResize.onMouseDown}
              className={`resize-handle ${leftResize.isDragging ? 'dragging' : ''}`}
            />
          </>
        )}

        {/* Center Column: Editor / Analytics + Bottom Problems Drawer */}
        <main className="flex-1 flex flex-col min-w-0 min-h-0 overflow-hidden">
          {workbenchMode === 'analytics' ? (
            <AnalyticsView
              fiscalYear={fiscalYear}
              onChangeFiscalYear={setFiscalYear}
              onReturnToEditor={() => setWorkbenchMode('editor')}
              onOpenRuleInProblems={(rule) => {
                setProblemsRuleFilter(rule);
                setProblemsRuleSignal((n) => n + 1);
                setProblemsOpen(true);
              }}
              onNavigate={(target, toSide) => handleNavigate(target, focusedPane, toSide)}
            />
          ) : (
            <EditorWorkspace
              leftPane={leftPane}
              rightPane={rightPane}
              splitMode={splitMode}
              focusedPane={focusedPane}
              fiscalYear={fiscalYear}
              stats={stats}
              onFocusPane={setFocusedPane}
              onSelectTab={handleSelectTab}
              onCloseTab={handleCloseTab}
              onUpdateTab={handleUpdateTab}
              onGoBack={handleGoBack}
              onGoForward={handleGoForward}
              onCloseSplit={() => {
                setSplitMode(false);
                setFocusedPane('left');
              }}
              onNavigate={handleNavigate}
              onSearchTerm={handleOpenSearchWithQuery}
              onQuickAddNote={handleQuickAddNote}
              onOpenCommandPalette={() => setCommandPaletteOpen(true)}
              onOpenAnalytics={() => setWorkbenchMode('analytics')}
              onOpenProblems={() => setProblemsOpen(true)}
              onOpenAi={handleToggleAi}
              onLoadedProjectDetail={setActiveProjectDetail}
              onLoadedSpeechDetail={setActiveSpeechDetail}
              onLoadedRecipientDetail={setActiveRecipientDetail}
              onLoadedQuestionDetail={setActiveQuestionDetail}
            />
          )}

          {!zenMode && (
            <ProblemsDrawer
              open={problemsOpen}
              height={problemsHeight}
              onChangeHeight={setProblemsHeight}
              onClose={() => setProblemsOpen(false)}
              activeTab={activeEditorTab}
              fiscalYear={fiscalYear}
              ministries={stats?.ministries || []}
              initialRuleFilter={problemsRuleFilter}
              ruleFilterSignal={problemsRuleSignal}
              onNavigate={(target, toSide) => handleNavigate(target, focusedPane, toSide)}
            />
          )}
        </main>

        {/* Right Contextual Inspector */}
        {!zenMode && inspectorOpen && !aiOpen && (
          <>
            <div
              onMouseDown={rightResize.onMouseDown}
              className={`resize-handle ${rightResize.isDragging ? 'dragging' : ''}`}
            />
            <InspectorPanel
              open={inspectorOpen}
              width={rightResize.width}
              activeTab={activeEditorTab}
              activeWorkspaceProjectId={activeWorkspaceProjectId}
              activeWorkspaceProjectName={activeWorkspaceProject?.name || '一般調査ノート'}
              projectDetail={activeProjectDetail}
              speechDetail={activeSpeechDetail}
              recipientDetail={activeRecipientDetail}
              questionDetail={activeQuestionDetail}
              pendingNoteDraft={pendingNoteDraft}
              annotationsRefreshSignal={annotationsRefreshSignal}
              onAnnotationsChanged={() => {
                setAnnotationsRefreshSignal((n) => n + 1);
                refreshWorkspaceProjects();
              }}
              onSearchTerm={handleOpenSearchWithQuery}
              onNavigate={(target, toSide) => handleNavigate(target, focusedPane, toSide)}
              onClose={() => setInspectorOpen(false)}
            />
          </>
        )}

        {/* Right AI Policy RAG & Draft Checker Drawer */}
        {!zenMode && aiOpen && (
          <>
            <div
              onMouseDown={aiResize.onMouseDown}
              className={`resize-handle ${aiResize.isDragging ? 'dragging' : ''}`}
            />
            <AssistantPanel
              open={aiOpen}
              width={aiResize.width}
              activeTab={activeEditorTab}
              fiscalYear={fiscalYear}
              activeWorkspaceProjectId={activeWorkspaceProjectId}
              onNavigate={(target, toSide) => handleNavigate(target, focusedPane, toSide)}
              onClose={() => setAiOpen(false)}
            />
          </>
        )}
      </div>

      {/* Bottom Status Bar */}
      {!zenMode && (
        <StatusBar
          health={health}
          stats={stats}
          activeTab={activeEditorTab}
          fiscalYear={fiscalYear}
          problemsOpen={problemsOpen}
          onToggleProblems={() => setProblemsOpen((v) => !v)}
          onOpenShortcuts={() => setShortcutsOpen(true)}
        />
      )}

      {/* Modals */}
      <CommandPalette
        open={commandPaletteOpen}
        onClose={() => setCommandPaletteOpen(false)}
        fiscalYear={fiscalYear}
        theme={theme}
        splitMode={splitMode}
        inspectorOpen={inspectorOpen}
        aiOpen={aiOpen}
        problemsOpen={problemsOpen}
        zenMode={zenMode}
        onToggleTheme={toggleTheme}
        onToggleSplit={handleToggleSplit}
        onToggleInspector={handleToggleInspector}
        onToggleAi={handleToggleAi}
        onToggleProblems={() => setProblemsOpen((v) => !v)}
        onToggleZen={() => setZenMode((v) => !v)}
        onOpenAnalytics={() => setWorkbenchMode('analytics')}
        onOpenBudgets={handleOpenBudgetsTab}
        onOpenSearchSidebar={() => {
          setActivityTab('search');
          setSidebarOpen(true);
          setSearchFocusTrigger((n) => n + 1);
        }}
        onOpenHistorySidebar={() => {
          setActivityTab('history');
          setSidebarOpen(true);
          setHistoryRefreshSignal((n) => n + 1);
        }}
        onOpenProjectManager={() => {
          setProjectManagerCreate(false);
          setProjectManagerOpen(true);
        }}
        onOpenShortcuts={() => setShortcutsOpen(true)}
        onNavigate={(target, toSide) => handleNavigate(target, focusedPane, toSide)}
      />

      <KeyboardShortcutsModal
        open={shortcutsOpen}
        onClose={() => setShortcutsOpen(false)}
      />

      <ProjectManagerModal
        open={projectManagerOpen}
        initialCreateMode={projectManagerCreate}
        projects={workspaceProjects}
        activeProjectId={activeWorkspaceProjectId}
        onSelectProject={handleSelectWorkspaceProject}
        onProjectsChanged={refreshWorkspaceProjects}
        onClose={() => setProjectManagerOpen(false)}
      />
    </div>
  );
}
