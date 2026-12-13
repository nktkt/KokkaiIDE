import type {
  ActivityTab,
  EditorTab,
  NavTarget,
  WorkspaceProject,
} from '../../types/api';
import { DietExplorerView } from './DietExplorerView';
import { HistoryView } from './HistoryView';
import { QuestionsExplorerView } from './QuestionsExplorerView';
import { RecipientsExplorerView } from './RecipientsExplorerView';
import { RsExplorerView } from './RsExplorerView';
import { SearchView } from './SearchView';
import { WorkspaceNotesView } from './WorkspaceNotesView';

interface SidebarProps {
  open: boolean;
  width: number;
  activeTab: ActivityTab;
  fiscalYear: number | null;
  ministries: string[];
  activeEditorTab: EditorTab | null;
  searchFocusTrigger: number;
  externalSearchQuery: string | null;
  externalSearchSignal: number;
  historyRefreshSignal: number;
  workspaceProjects: WorkspaceProject[];
  activeWorkspaceProjectId: string;
  annotationsRefreshSignal: number;
  onSelectWorkspaceProject: (id: string) => void;
  onOpenProjectManager: (createNew?: boolean) => void;
  onAnnotationsChanged: () => void;
  onSearchExecuted: (q: string) => void;
  onReRunSearch: (q: string) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function Sidebar({
  open,
  width,
  activeTab,
  fiscalYear,
  ministries,
  activeEditorTab,
  searchFocusTrigger,
  externalSearchQuery,
  externalSearchSignal,
  historyRefreshSignal,
  workspaceProjects,
  activeWorkspaceProjectId,
  annotationsRefreshSignal,
  onSelectWorkspaceProject,
  onOpenProjectManager,
  onAnnotationsChanged,
  onSearchExecuted,
  onReRunSearch,
  onNavigate,
}: SidebarProps) {
  if (!open) return null;

  return (
    <aside
      style={{
        width: `${width}px`,
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
      className="shrink-0 h-full border-r flex flex-col min-h-0 overflow-hidden"
    >
      {activeTab === 'projects' && (
        <RsExplorerView
          fiscalYear={fiscalYear}
          activeProjectId={activeEditorTab?.kind === 'project' ? activeEditorTab.id : null}
          onNavigate={onNavigate}
        />
      )}
      {activeTab === 'diet' && (
        <DietExplorerView
          activeSpeechId={activeEditorTab?.kind === 'speech' ? activeEditorTab.id : null}
          activeMeetingId={activeEditorTab?.kind === 'meeting' ? activeEditorTab.id : null}
          onNavigate={onNavigate}
        />
      )}
      {activeTab === 'questions' && (
        <QuestionsExplorerView
          activeQuestionId={activeEditorTab?.kind === 'question' ? activeEditorTab.id : null}
          onNavigate={onNavigate}
        />
      )}
      {activeTab === 'recipients' && (
        <RecipientsExplorerView
          fiscalYear={fiscalYear}
          ministries={ministries}
          activeCorporateNumber={activeEditorTab?.kind === 'recipient' ? activeEditorTab.id : null}
          onNavigate={onNavigate}
        />
      )}
      {activeTab === 'search' && (
        <SearchView
          fiscalYear={fiscalYear}
          focusTrigger={searchFocusTrigger}
          externalQuery={externalSearchQuery}
          externalQuerySignal={externalSearchSignal}
          onSearchExecuted={onSearchExecuted}
          onNavigate={onNavigate}
        />
      )}
      {activeTab === 'workspace' && (
        <WorkspaceNotesView
          workspaceProjects={workspaceProjects}
          activeProjectId={activeWorkspaceProjectId}
          refreshSignal={annotationsRefreshSignal}
          onSelectProject={onSelectWorkspaceProject}
          onOpenProjectManager={onOpenProjectManager}
          onAnnotationsChanged={onAnnotationsChanged}
          onNavigate={onNavigate}
        />
      )}
      {activeTab === 'history' && (
        <HistoryView
          refreshSignal={historyRefreshSignal}
          onNavigate={onNavigate}
          onReRunSearch={onReRunSearch}
        />
      )}
    </aside>
  );
}
