import { useEffect, useState } from 'react';
import {
  Building2,
  FileQuestion,
  FolderTree,
  History,
  Landmark,
  Loader2,
  Search,
  Trash2,
  Wallet,
} from 'lucide-react';
import { api } from '../../api/client';
import type { ActivityHistoryItem, NavTarget } from '../../types/api';

interface HistoryViewProps {
  refreshSignal: number;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
  onReRunSearch: (q: string) => void;
}

export function HistoryView({
  refreshSignal,
  onNavigate,
  onReRunSearch,
}: HistoryViewProps) {
  const [items, setItems] = useState<ActivityHistoryItem[]>([]);
  const [kindFilter, setKindFilter] = useState('');
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    api
      .getHistory({ kind: kindFilter || undefined, limit: 60 }, controller.signal)
      .then((res) => setItems(res.items))
      .catch(() => {})
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [kindFilter, refreshSignal]);

  const handleClear = async () => {
    try {
      await api.clearHistory();
      setItems([]);
    } catch {
      // ignore
    }
  };

  const renderIcon = (item: ActivityHistoryItem) => {
    if (item.kind === 'search') return <Search className="w-3.5 h-3.5" style={{ color: 'var(--accent-primary)' }} />;
    if (item.target_type === 'speech' || item.target_type === 'meeting') {
      return <Landmark className="w-3.5 h-3.5" style={{ color: 'var(--accent-diet)' }} />;
    }
    if (item.target_type === 'recipient') {
      return <Building2 className="w-3.5 h-3.5" style={{ color: 'var(--accent-recipient)' }} />;
    }
    if (item.target_type === 'question') {
      return <FileQuestion className="w-3.5 h-3.5" style={{ color: 'var(--accent-question)' }} />;
    }
    if (item.target_type === 'budgets') {
      return <Wallet className="w-3.5 h-3.5" style={{ color: 'var(--accent-budget)' }} />;
    }
    return <FolderTree className="w-3.5 h-3.5" style={{ color: 'var(--accent-primary)' }} />;
  };

  const handleClick = (item: ActivityHistoryItem, toSide: boolean) => {
    if (item.kind === 'search' && item.query_text) {
      onReRunSearch(item.query_text);
      return;
    }
    if (item.target_type && item.target_id) {
      const kind =
        item.target_type === 'speech'
          ? 'speech'
          : item.target_type === 'meeting'
            ? 'meeting'
            : item.target_type === 'recipient'
              ? 'recipient'
              : item.target_type === 'question'
                ? 'question'
                : item.target_type === 'budgets'
                  ? 'budgets'
                  : 'project';
      onNavigate(
        {
          kind,
          id: item.target_id,
          title: item.title,
          fiscalYear: item.fiscal_year,
        },
        toSide
      );
    }
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      <div
        className="p-2.5 border-b space-y-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center justify-between">
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: 'var(--text-secondary)' }}
          >
            検索・閲覧履歴
          </span>
          {items.length > 0 && (
            <button
              type="button"
              onClick={handleClear}
              className="text-[10.5px] inline-flex items-center gap-1 hover:underline cursor-pointer"
              style={{ color: 'var(--note-rose)' }}
            >
              <Trash2 className="w-3 h-3" />
              全消去
            </button>
          )}
        </div>

        <div className="flex items-center gap-1 flex-wrap">
          {(
            [
              ['', 'すべて'],
              ['search', '検索'],
              ['view', '閲覧'],
            ] as const
          ).map(([val, label]) => (
            <button
              key={val || 'all'}
              type="button"
              onClick={() => setKindFilter(val)}
              className="px-2 py-0.5 rounded border text-[10.5px] cursor-pointer"
              style={{
                backgroundColor: kindFilter === val ? 'var(--bg-active)' : 'var(--bg-canvas)',
                borderColor: kindFilter === val ? 'var(--accent-primary)' : 'var(--border-subtle)',
                color: kindFilter === val ? 'var(--text-primary)' : 'var(--text-muted)',
              }}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
        {loading ? (
          <div className="py-8 flex justify-center">
            <Loader2 className="w-4 h-4 animate-spin" style={{ color: 'var(--text-muted)' }} />
          </div>
        ) : items.length === 0 ? (
          <div className="py-10 text-center space-y-1.5 text-xs" style={{ color: 'var(--text-muted)' }}>
            <History className="w-5 h-5 mx-auto opacity-50" />
            <div>まだ履歴がありません</div>
          </div>
        ) : (
          items.map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={(e) => handleClick(item, e.metaKey || e.ctrlKey)}
              className="w-full text-left px-2.5 py-2 hover:bg-white/5 cursor-pointer flex items-start gap-2"
            >
              <div className="mt-0.5 shrink-0">{renderIcon(item)}</div>
              <div className="flex-1 min-w-0">
                <div className="text-xs font-medium truncate" style={{ color: 'var(--text-primary)' }}>
                  {item.title || item.query_text || item.target_id}
                </div>
                <div className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                  {item.created_at.slice(0, 16).replace('T', ' ')}
                </div>
              </div>
            </button>
          ))
        )}
      </div>
    </div>
  );
}
