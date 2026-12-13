import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  Folder,
  FolderOpen,
  Landmark,
  Loader2,
  Search,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, ProjectTreeResponse } from '../../types/api';
import {
  formatNumber,
  formatRate,
  formatYen,
  getExecutionRateColor,
} from '../../utils/format';

interface RsExplorerViewProps {
  fiscalYear: number | null;
  activeProjectId: string | null;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function RsExplorerView({
  fiscalYear,
  activeProjectId,
  onNavigate,
}: RsExplorerViewProps) {
  const [tree, setTree] = useState<ProjectTreeResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [queryInput, setQueryInput] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [fundOnly, setFundOnly] = useState(false);

  const [expandedMinistries, setExpandedMinistries] = useState<Record<string, boolean>>({});
  const [expandedBureaus, setExpandedBureaus] = useState<Record<string, boolean>>({});

  useEffect(() => {
    const t = setTimeout(() => setDebouncedQuery(queryInput.trim()), 240);
    return () => clearTimeout(t);
  }, [queryInput]);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getProjectsTree(
        {
          fiscal_year: fiscalYear ?? undefined,
          is_fund: fundOnly ? true : undefined,
          q: debouncedQuery || undefined,
        },
        controller.signal
      )
      .then((res) => {
        setTree(res);
        // Auto-expand first ministry (or top matches when filtering)
        if (debouncedQuery) {
          const mExp: Record<string, boolean> = {};
          const bExp: Record<string, boolean> = {};
          for (const m of res.ministries.slice(0, 6)) {
            mExp[m.ministry] = true;
            for (const b of m.bureaus.slice(0, 4)) {
              bExp[`${m.ministry}::${b.bureau}`] = true;
            }
          }
          setExpandedMinistries(mExp);
          setExpandedBureaus(bExp);
        } else if (res.ministries.length > 0) {
          setExpandedMinistries((prev) =>
            Object.keys(prev).length > 0 ? prev : { [res.ministries[0].ministry]: true }
          );
        }
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') {
          setError(err?.message || '行政事業ツリーの読み込みに失敗しました');
        }
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [fiscalYear, fundOnly, debouncedQuery]);

  const toggleMinistry = (m: string) =>
    setExpandedMinistries((prev) => ({ ...prev, [m]: !prev[m] }));
  const toggleBureau = (key: string) =>
    setExpandedBureaus((prev) => ({ ...prev, [key]: !prev[key] }));

  return (
    <div className="flex flex-col h-full min-h-0">
      {/* Header & Filter Controls */}
      <div
        className="p-2.5 border-b space-y-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center justify-between gap-2">
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: 'var(--text-secondary)' }}
          >
            行政事業レビュー (RS)
          </span>
          {tree && (
            <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
              {tree.fiscal_year ? `FY${tree.fiscal_year} · ` : ''}
              {formatNumber(tree.total_projects)}件
            </span>
          )}
        </div>

        <div className="relative">
          <Search
            className="w-3.5 h-3.5 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
            style={{ color: 'var(--text-muted)' }}
          />
          <input
            type="text"
            value={queryInput}
            onChange={(e) => setQueryInput(e.target.value)}
            placeholder="事業名・省庁・部局で絞り込み…"
            className="w-full h-7 pl-7 pr-6 rounded-md border text-xs outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          />
          {queryInput && (
            <button
              type="button"
              onClick={() => setQueryInput('')}
              className="absolute right-1.5 top-1/2 -translate-y-1/2 cursor-pointer"
              style={{ color: 'var(--text-muted)' }}
            >
              <X className="w-3.5 h-3.5" />
            </button>
          )}
        </div>

        <div className="flex items-center justify-between gap-2 text-[11px]">
          <button
            type="button"
            onClick={() => setFundOnly((v) => !v)}
            className="px-2 py-0.5 rounded border text-[10.5px] font-medium cursor-pointer transition-colors"
            style={{
              backgroundColor: fundOnly ? 'var(--accent-fund-bg)' : 'var(--bg-canvas)',
              borderColor: fundOnly ? 'var(--accent-fund-border)' : 'var(--border-default)',
              color: fundOnly ? 'var(--accent-fund)' : 'var(--text-secondary)',
            }}
          >
            基金事業のみ
          </button>
          {tree && (
            <span className="font-mono-ide text-[10px] truncate" style={{ color: 'var(--accent-budget)' }}>
              計 {formatYen(tree.total_budget)}
            </span>
          )}
        </div>
      </div>

      {/* Tree Body */}
      <div className="flex-1 overflow-y-auto p-1.5 space-y-0.5">
        {loading && !tree ? (
          <div className="py-10 flex flex-col items-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>省庁・行政事業ツリーを読み込み中…</span>
          </div>
        ) : error ? (
          <div className="p-3 text-xs" style={{ color: 'var(--note-rose)' }}>
            {error}
          </div>
        ) : !tree || tree.ministries.length === 0 ? (
          <div className="py-10 text-center text-xs px-3" style={{ color: 'var(--text-muted)' }}>
            該当する行政事業データがありません
          </div>
        ) : (
          tree.ministries.map((m) => {
            const mOpen = Boolean(expandedMinistries[m.ministry]);
            return (
              <div key={m.ministry} className="select-none">
                {/* Ministry Row */}
                <button
                  type="button"
                  onClick={() => toggleMinistry(m.ministry)}
                  className="w-full text-left px-1.5 py-1.5 rounded-md flex items-center gap-1.5 hover:bg-white/5 cursor-pointer"
                >
                  {mOpen ? (
                    <ChevronDown className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--text-muted)' }} />
                  ) : (
                    <ChevronRight className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--text-muted)' }} />
                  )}
                  <Landmark className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-primary)' }} />
                  <span className="text-xs font-semibold truncate flex-1" style={{ color: 'var(--text-primary)' }}>
                    {m.ministry || '（省庁不明）'}
                  </span>
                  <span className="font-mono-ide text-[10px] shrink-0" style={{ color: 'var(--accent-budget)' }}>
                    {formatYen(m.total_budget)}
                  </span>
                  <span
                    className="font-mono-ide text-[9.5px] px-1 rounded shrink-0"
                    style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-muted)' }}
                  >
                    {m.project_count}
                  </span>
                </button>

                {/* Bureaus */}
                {mOpen && (
                  <div className="pl-3 space-y-0.5 mt-0.5">
                    {m.bureaus.map((b) => {
                      const bKey = `${m.ministry}::${b.bureau}`;
                      const bOpen = Boolean(expandedBureaus[bKey]);
                      return (
                        <div key={bKey}>
                          <button
                            type="button"
                            onClick={() => toggleBureau(bKey)}
                            className="w-full text-left px-1.5 py-1 rounded flex items-center gap-1.5 hover:bg-white/5 cursor-pointer"
                          >
                            {bOpen ? (
                              <ChevronDown className="w-3 h-3 shrink-0" style={{ color: 'var(--text-muted)' }} />
                            ) : (
                              <ChevronRight className="w-3 h-3 shrink-0" style={{ color: 'var(--text-muted)' }} />
                            )}
                            {bOpen ? (
                              <FolderOpen className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-def)' }} />
                            ) : (
                              <Folder className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--text-muted)' }} />
                            )}
                            <span
                              className="text-[11.5px] truncate flex-1"
                              style={{ color: 'var(--text-secondary)' }}
                            >
                              {b.bureau || '（部局区分なし）'}
                            </span>
                            <span
                              className="font-mono-ide text-[9.5px] shrink-0"
                              style={{ color: 'var(--text-muted)' }}
                            >
                              {b.project_count}
                            </span>
                          </button>

                          {/* Projects */}
                          {bOpen && (
                            <div className="pl-4 space-y-0.5 mt-0.5">
                              {b.projects.map((p) => {
                                const isSelected = activeProjectId === p.project_id;
                                return (
                                  <button
                                    key={p.project_id}
                                    type="button"
                                    onClick={(e) =>
                                      onNavigate(
                                        {
                                          kind: 'project',
                                          id: p.project_id,
                                          title: p.project_name,
                                          subtitle: m.ministry,
                                          fiscalYear: tree.fiscal_year,
                                        },
                                        e.metaKey || e.ctrlKey
                                      )
                                    }
                                    title={`${p.project_name}\n予算: ${formatYen(p.total_budget)} / 執行率: ${formatRate(p.execution_rate)}`}
                                    className="w-full text-left px-2 py-1.5 rounded-md transition-colors cursor-pointer space-y-0.5"
                                    style={{
                                      backgroundColor: isSelected
                                        ? 'var(--accent-ref-bg)'
                                        : 'transparent',
                                      borderLeft: isSelected
                                        ? '2px solid var(--accent-primary)'
                                        : '2px solid transparent',
                                    }}
                                  >
                                    <div className="flex items-start gap-1">
                                      <span
                                        className="text-[11.5px] leading-snug line-clamp-2 flex-1"
                                        style={{
                                          color: isSelected
                                            ? 'var(--text-primary)'
                                            : 'var(--text-secondary)',
                                          fontWeight: isSelected ? 600 : 400,
                                        }}
                                      >
                                        {p.project_name}
                                      </span>
                                    </div>
                                    <div className="flex items-center gap-1.5 flex-wrap font-mono-ide text-[9.5px]">
                                      <span style={{ color: 'var(--accent-budget)' }}>
                                        {formatYen(p.total_budget)}
                                      </span>
                                      <span style={{ color: getExecutionRateColor(p.execution_rate) }}>
                                        {formatRate(p.execution_rate)}
                                      </span>
                                      {p.is_fund && (
                                        <span
                                          className="px-1 rounded"
                                          style={{
                                            backgroundColor: 'var(--accent-fund-bg)',
                                            color: 'var(--accent-fund)',
                                          }}
                                        >
                                          基金
                                        </span>
                                      )}
                                      {p.diagnostic_count > 0 && (
                                        <span
                                          className="inline-flex items-center gap-0.5 px-1 rounded ml-auto"
                                          style={{
                                            backgroundColor: 'var(--note-amber-bg)',
                                            color: 'var(--note-amber)',
                                          }}
                                        >
                                          <AlertTriangle className="w-2.5 h-2.5" />
                                          {p.diagnostic_count}
                                        </span>
                                      )}
                                    </div>
                                  </button>
                                );
                              })}
                            </div>
                          )}
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
