import type {
  EditorTab,
  NavTarget,
  PaneState,
  ProjectDetailResponse,
  QuestionDetailResponse,
  RecipientDetailResponse,
  SpeechDetailResponse,
  StatsResponse,
} from '../../types/api';
import { EditorPane } from './EditorPane';

interface EditorWorkspaceProps {
  leftPane: PaneState;
  rightPane: PaneState;
  splitMode: boolean;
  focusedPane: 'left' | 'right';
  fiscalYear: number | null;
  stats: StatsResponse | null;
  onFocusPane: (pane: 'left' | 'right') => void;
  onSelectTab: (pane: 'left' | 'right', tabId: string) => void;
  onCloseTab: (pane: 'left' | 'right', tabId: string) => void;
  onUpdateTab: (pane: 'left' | 'right', tabId: string, patch: Partial<EditorTab>) => void;
  onGoBack: (pane: 'left' | 'right') => void;
  onGoForward: (pane: 'left' | 'right') => void;
  onCloseSplit: () => void;
  onNavigate: (target: NavTarget, fromPane: 'left' | 'right', toSide?: boolean) => void;
  onSearchTerm: (q: string) => void;
  onQuickAddNote: (
    targetType: string,
    targetId: string,
    targetTitle: string,
    fiscalYear: number | null,
    quoteText: string,
    anchorLine: number
  ) => void;
  onOpenCommandPalette: () => void;
  onOpenAnalytics: () => void;
  onOpenProblems: () => void;
  onOpenAi: () => void;
  onLoadedProjectDetail: (detail: ProjectDetailResponse) => void;
  onLoadedSpeechDetail: (detail: SpeechDetailResponse) => void;
  onLoadedRecipientDetail: (detail: RecipientDetailResponse) => void;
  onLoadedQuestionDetail: (detail: QuestionDetailResponse) => void;
}

export function EditorWorkspace({
  leftPane,
  rightPane,
  splitMode,
  focusedPane,
  fiscalYear,
  stats,
  onFocusPane,
  onSelectTab,
  onCloseTab,
  onUpdateTab,
  onGoBack,
  onGoForward,
  onCloseSplit,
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
}: EditorWorkspaceProps) {
  return (
    <div className="flex-1 flex min-w-0 min-h-0 h-full overflow-hidden">
      <EditorPane
        paneId="left"
        pane={leftPane}
        isFocused={!splitMode || focusedPane === 'left'}
        fiscalYear={fiscalYear}
        stats={stats}
        onFocus={() => onFocusPane('left')}
        onSelectTab={(tabId) => onSelectTab('left', tabId)}
        onCloseTab={(tabId) => onCloseTab('left', tabId)}
        onUpdateTab={(tabId, patch) => onUpdateTab('left', tabId, patch)}
        onGoBack={() => onGoBack('left')}
        onGoForward={() => onGoForward('left')}
        onNavigate={onNavigate}
        onSearchTerm={onSearchTerm}
        onQuickAddNote={onQuickAddNote}
        onOpenCommandPalette={onOpenCommandPalette}
        onOpenAnalytics={onOpenAnalytics}
        onOpenProblems={onOpenProblems}
        onOpenAi={onOpenAi}
        onLoadedProjectDetail={onLoadedProjectDetail}
        onLoadedSpeechDetail={onLoadedSpeechDetail}
        onLoadedRecipientDetail={onLoadedRecipientDetail}
        onLoadedQuestionDetail={onLoadedQuestionDetail}
      />

      {splitMode && (
        <>
          <div className="w-px shrink-0" style={{ backgroundColor: 'var(--border-default)' }} />
          <EditorPane
            paneId="right"
            pane={rightPane}
            isFocused={focusedPane === 'right'}
            fiscalYear={fiscalYear}
            stats={stats}
            onFocus={() => onFocusPane('right')}
            onSelectTab={(tabId) => onSelectTab('right', tabId)}
            onCloseTab={(tabId) => onCloseTab('right', tabId)}
            onUpdateTab={(tabId, patch) => onUpdateTab('right', tabId, patch)}
            onGoBack={() => onGoBack('right')}
            onGoForward={() => onGoForward('right')}
            onCloseSplitPane={onCloseSplit}
            onNavigate={onNavigate}
            onSearchTerm={onSearchTerm}
            onQuickAddNote={onQuickAddNote}
            onOpenCommandPalette={onOpenCommandPalette}
            onOpenAnalytics={onOpenAnalytics}
            onOpenProblems={onOpenProblems}
            onOpenAi={onOpenAi}
            onLoadedProjectDetail={onLoadedProjectDetail}
            onLoadedSpeechDetail={onLoadedSpeechDetail}
            onLoadedRecipientDetail={onLoadedRecipientDetail}
            onLoadedQuestionDetail={onLoadedQuestionDetail}
          />
        </>
      )}
    </div>
  );
}
