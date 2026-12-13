import {
  ArrowLeft,
  ArrowRight,
  Building2,
  FileQuestion,
  FolderTree,
  Landmark,
  MessageSquareText,
  Wallet,
  X,
} from 'lucide-react';
import type { EditorTab } from '../../types/api';

interface TabBarProps {
  tabs: EditorTab[];
  activeTabId: string | null;
  isFocusedPane: boolean;
  canGoBack: boolean;
  canGoForward: boolean;
  onGoBack: () => void;
  onGoForward: () => void;
  onSelectTab: (tabId: string) => void;
  onCloseTab: (tabId: string) => void;
  onCloseSplitPane?: () => void;
}

function getTabAppearance(tab: EditorTab) {
  switch (tab.kind) {
    case 'project':
      return { Icon: FolderTree, accent: 'var(--accent-primary)' };
    case 'speech':
      return { Icon: Landmark, accent: 'var(--accent-diet)' };
    case 'meeting':
      return { Icon: MessageSquareText, accent: 'var(--accent-diet)' };
    case 'recipient':
      return { Icon: Building2, accent: 'var(--accent-recipient)' };
    case 'question':
      return { Icon: FileQuestion, accent: 'var(--accent-question)' };
    case 'budgets':
      return { Icon: Wallet, accent: 'var(--accent-budget)' };
  }
}

export function TabBar({
  tabs,
  activeTabId,
  isFocusedPane,
  canGoBack,
  canGoForward,
  onGoBack,
  onGoForward,
  onSelectTab,
  onCloseTab,
  onCloseSplitPane,
}: TabBarProps) {
  return (
    <div
      className="h-9 shrink-0 flex items-center border-b select-none"
      style={{
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
    >
      {/* Back / Forward Navigation */}
      <div
        className="flex items-center px-1.5 gap-0.5 border-r h-full shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <button
          type="button"
          onClick={onGoBack}
          disabled={!canGoBack}
          title="戻る (⌥←)"
          className="p-1 rounded transition-colors disabled:opacity-30 cursor-pointer disabled:cursor-default"
          style={{ color: 'var(--text-secondary)' }}
        >
          <ArrowLeft className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={onGoForward}
          disabled={!canGoForward}
          title="進む (⌥→)"
          className="p-1 rounded transition-colors disabled:opacity-30 cursor-pointer disabled:cursor-default"
          style={{ color: 'var(--text-secondary)' }}
        >
          <ArrowRight className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Scrollable Tabs */}
      <div className="flex-1 flex items-center h-full overflow-x-auto min-w-0">
        {tabs.map((tab) => {
          const isActive = tab.tabId === activeTabId;
          const { Icon, accent } = getTabAppearance(tab);
          return (
            <div
              key={tab.tabId}
              onClick={() => onSelectTab(tab.tabId)}
              onMouseDown={(e) => {
                if (e.button === 1) {
                  e.preventDefault();
                  onCloseTab(tab.tabId);
                }
              }}
              title={tab.title}
              className="group relative h-full px-3 flex items-center gap-1.5 border-r shrink-0 max-w-[230px] cursor-pointer transition-colors"
              style={{
                backgroundColor: isActive ? 'var(--bg-canvas)' : 'transparent',
                borderColor: 'var(--border-subtle)',
                color: isActive ? 'var(--text-primary)' : 'var(--text-muted)',
              }}
            >
              {isActive && (
                <span
                  className="absolute top-0 left-0 right-0 h-[2px]"
                  style={{
                    backgroundColor: isFocusedPane ? accent : 'var(--border-strong)',
                  }}
                />
              )}

              <Icon
                className="w-3.5 h-3.5 shrink-0"
                style={{ color: isActive ? accent : 'var(--text-muted)' }}
              />
              <span className="text-xs font-medium truncate">{tab.title}</span>
              {tab.kind === 'project' && tab.fiscalYear && (
                <span className="font-mono-ide text-[9.5px] opacity-65 shrink-0">
                  {tab.fiscalYear}
                </span>
              )}
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onCloseTab(tab.tabId);
                }}
                title="タブを閉じる"
                className="ml-0.5 p-0.5 rounded opacity-0 group-hover:opacity-100 hover:bg-white/10 transition-opacity cursor-pointer"
                style={{
                  opacity: isActive ? 0.7 : undefined,
                  color: 'var(--text-muted)',
                }}
              >
                <X className="w-3 h-3" />
              </button>
            </div>
          );
        })}
      </div>

      {onCloseSplitPane && (
        <div
          className="flex items-center px-1.5 border-l h-full shrink-0"
          style={{ borderColor: 'var(--border-subtle)' }}
        >
          <button
            type="button"
            onClick={onCloseSplitPane}
            title="分割ペインを閉じる"
            className="p-1 rounded hover:bg-white/10 cursor-pointer"
            style={{ color: 'var(--text-muted)' }}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}
    </div>
  );
}
