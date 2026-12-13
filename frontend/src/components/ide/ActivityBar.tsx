import {
  BarChart3,
  Building2,
  FileQuestion,
  FolderKanban,
  FolderTree,
  History,
  Landmark,
  Search,
  Wallet,
} from 'lucide-react';
import type { ActivityTab, StatsResponse, WorkbenchMode } from '../../types/api';
import { formatCompactCount } from '../../utils/format';

interface ActivityBarProps {
  activeTab: ActivityTab;
  sidebarOpen: boolean;
  workbenchMode: WorkbenchMode;
  stats: StatsResponse | null;
  annotationCount: number;
  onSelectTab: (tab: ActivityTab) => void;
  onOpenAnalytics: () => void;
  onOpenBudgetsTab: () => void;
}

interface ActivitySpec {
  id: ActivityTab;
  label: string;
  shortcut?: string;
  icon: React.ComponentType<{ className?: string }>;
  accent: string;
  badgeText?: string;
  badgeBg?: string;
  badgeColor?: string;
}

export function ActivityBar({
  activeTab,
  sidebarOpen,
  workbenchMode,
  stats,
  annotationCount,
  onSelectTab,
  onOpenAnalytics,
  onOpenBudgetsTab,
}: ActivityBarProps) {
  const c = stats?.counts;

  const explorerItems: ActivitySpec[] = [
    {
      id: 'projects',
      label: '行政事業 (RS Explorer)',
      icon: FolderTree,
      accent: 'var(--accent-primary)',
      badgeText: c && c.rs_projects > 0 ? formatCompactCount(c.rs_projects) : undefined,
      badgeBg: 'var(--accent-ref-bg)',
      badgeColor: 'var(--accent-primary)',
    },
    {
      id: 'diet',
      label: '国会会議録 (Diet Explorer)',
      icon: Landmark,
      accent: 'var(--accent-diet)',
      badgeText: c && c.diet_speeches > 0 ? formatCompactCount(c.diet_speeches) : undefined,
      badgeBg: 'var(--accent-diet-bg)',
      badgeColor: 'var(--accent-diet)',
    },
    {
      id: 'questions',
      label: '質問主意書・答弁書',
      icon: FileQuestion,
      accent: 'var(--accent-question)',
      badgeText: c && c.diet_questions > 0 ? formatCompactCount(c.diet_questions) : undefined,
      badgeBg: 'var(--accent-question-bg)',
      badgeColor: 'var(--accent-question)',
    },
    {
      id: 'recipients',
      label: '支出先・法人逆引き',
      icon: Building2,
      accent: 'var(--accent-recipient)',
    },
    {
      id: 'search',
      label: 'PGroonga 横断検索',
      shortcut: '⌘⇧F',
      icon: Search,
      accent: 'var(--accent-primary)',
    },
  ];

  const lowerItems: ActivitySpec[] = [
    {
      id: 'workspace',
      label: '案件管理・リサーチノート',
      icon: FolderKanban,
      accent: 'var(--note-amber)',
      badgeText: annotationCount > 0 ? formatCompactCount(annotationCount) : undefined,
      badgeBg: 'var(--note-amber-bg)',
      badgeColor: 'var(--note-amber)',
    },
    {
      id: 'history',
      label: '検索・閲覧履歴',
      icon: History,
      accent: 'var(--text-primary)',
    },
  ];

  const renderBtn = (item: ActivitySpec) => {
    const Icon = item.icon;
    const isActive = sidebarOpen && activeTab === item.id;
    return (
      <button
        key={item.id}
        type="button"
        onClick={() => onSelectTab(item.id)}
        aria-label={item.label}
        title={item.shortcut ? `${item.label} (${item.shortcut})` : item.label}
        data-testid={`activity-tab-${item.id}`}
        className="relative w-10 h-9 rounded-md flex items-center justify-center transition-colors cursor-pointer shrink-0"
        style={{
          color: isActive ? item.accent : 'var(--text-muted)',
          backgroundColor: isActive ? 'var(--bg-hover)' : 'transparent',
        }}
      >
        {isActive && (
          <span
            className="absolute left-0 top-1.5 bottom-1.5 w-[2.5px] rounded-r"
            style={{ backgroundColor: item.accent }}
          />
        )}
        <Icon className="w-[18px] h-[18px]" />
        {item.badgeText && (
          <span
            className="absolute -top-0.5 -right-0.5 min-w-[16px] h-4 px-1 rounded-full font-mono-ide text-[8.5px] font-semibold flex items-center justify-center leading-none border"
            style={{
              backgroundColor: item.badgeBg || 'var(--bg-active)',
              color: item.badgeColor || 'var(--text-primary)',
              borderColor: 'var(--border-default)',
            }}
          >
            {item.badgeText}
          </span>
        )}
      </button>
    );
  };

  return (
    <aside
      className="w-12 shrink-0 flex flex-col items-center py-1.5 gap-0.5 border-r select-none overflow-y-auto"
      style={{
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
    >
      {explorerItems.map(renderBtn)}

      <div className="w-6 h-px my-1 shrink-0" style={{ backgroundColor: 'var(--border-default)' }} />

      {/* Direct Center Workbenches: Budgets & Analytics */}
      <button
        type="button"
        onClick={onOpenBudgetsTab}
        aria-label="財務省予算書ビューア"
        title="財務省予算書ビューア（一般会計・特別会計）"
        data-testid="activity-budgets"
        className="relative w-10 h-9 rounded-md flex items-center justify-center transition-colors cursor-pointer shrink-0 hover:bg-white/5"
        style={{
          color: 'var(--accent-budget)',
        }}
      >
        <Wallet className="w-[18px] h-[18px]" />
        {c && c.mof_budgets > 0 && (
          <span
            className="absolute -top-0.5 -right-0.5 min-w-[16px] h-4 px-1 rounded-full font-mono-ide text-[8.5px] font-semibold flex items-center justify-center leading-none border"
            style={{
              backgroundColor: 'var(--accent-budget-bg)',
              color: 'var(--accent-budget)',
              borderColor: 'var(--accent-budget-border)',
            }}
          >
            {formatCompactCount(c.mof_budgets)}
          </span>
        )}
      </button>

      <button
        type="button"
        onClick={onOpenAnalytics}
        aria-label="分析ダッシュボード"
        title="分析ダッシュボード（省庁予算・執行率・再委託深度・発言推移）"
        data-testid="activity-analytics"
        className="relative w-10 h-9 rounded-md flex items-center justify-center transition-colors cursor-pointer shrink-0"
        style={{
          color: workbenchMode === 'analytics' ? 'var(--accent-primary)' : 'var(--text-muted)',
          backgroundColor: workbenchMode === 'analytics' ? 'var(--bg-hover)' : 'transparent',
        }}
      >
        {workbenchMode === 'analytics' && (
          <span
            className="absolute left-0 top-1.5 bottom-1.5 w-[2.5px] rounded-r"
            style={{ backgroundColor: 'var(--accent-primary)' }}
          />
        )}
        <BarChart3 className="w-[18px] h-[18px]" />
      </button>

      <div className="w-6 h-px my-1 shrink-0" style={{ backgroundColor: 'var(--border-default)' }} />

      {lowerItems.map(renderBtn)}
    </aside>
  );
}
