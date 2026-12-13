import { useCallback, useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Info,
  Loader2,
  Search,
  X,
  XCircle,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  DiagnosticItem,
  DiagnosticsResponse,
  EditorTab,
  NavTarget,
} from '../../types/api';
import { formatNumber, getRuleLabel } from '../../utils/format';

interface ProblemsDrawerProps {
  open: boolean;
  height: number;
  onChangeHeight: (height: number) => void;
  onClose: () => void;
  activeTab: EditorTab | null;
  fiscalYear: number | null;
  ministries: string[];
  initialRuleFilter?: string | null;
  ruleFilterSignal?: number;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

const KNOWN_RULES = [
  'DEEP_SUBCONTRACT',
  'SINGLE_BID_HIGH',
  'LOW_EXECUTION',
  'KPI_DRIFT',
  'POLICY_OVERLAP',
];

function SeverityIcon({ severity }: { severity: string }) {
  const s = severity.toLowerCase();
  if (s === 'error' || s === 'critical') {
    return <XCircle className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--note-rose)' }} />;
  }
  if (s === 'warning' || s === 'warn') {
    return <AlertTriangle className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--note-amber)' }} />;
  }
  return <Info className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--note-sky)' }} />;
}

export function ProblemsDrawer({
  open,
  height,
  onChangeHeight,
  onClose,
  activeTab,
  fiscalYear,
  ministries,
  initialRuleFilter,
  ruleFilterSignal,
  onNavigate,
}: ProblemsDrawerProps) {
  const [scopeTab, setScopeTab] = useState<'all' | 'active'>('all');
  const [ruleCode, setRuleCode] = useState<string>('');
  const [severity, setSeverity] = useState<string>('');
  const [ministry, setMinistry] = useState<string>('');
  const [searchInput, setSearchInput] = useState('');
  const [debouncedQuery, setDebouncedQuery] = useState('');
  const [offset, setOffset] = useState(0);
  const limit = 50;

  const [data, setData] = useState<DiagnosticsResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const [activeTargetData, setActiveTargetData] = useState<DiagnosticsResponse | null>(null);
  const [activeTargetLoading, setActiveTargetLoading] = useState(false);

  // Sync external rule filter trigger (e.g. from Analytics dashboard)
  useEffect(() => {
    if (ruleFilterSignal && initialRuleFilter !== undefined) {
      setScopeTab('all');
      setRuleCode(initialRuleFilter || '');
      setOffset(0);
    }
  }, [ruleFilterSignal, initialRuleFilter]);

  // Debounce search query
  useEffect(() => {
    const t = setTimeout(() => {
      setDebouncedQuery(searchInput.trim());
      setOffset(0);
    }, 220);
    return () => clearTimeout(t);
  }, [searchInput]);

  // Vertical resize dragging
  const [dragging, setDragging] = useState(false);
  const dragStartRef = useRef<{ y: number; startHeight: number } | null>(null);

  const handleResizeStart = useCallback(
    (e: React.MouseEvent) => {
      e.preventDefault();
      setDragging(true);
      dragStartRef.current = { y: e.clientY, startHeight: height };

      const onMove = (ev: MouseEvent) => {
        if (!dragStartRef.current) return;
        const delta = dragStartRef.current.y - ev.clientY;
        const next = Math.max(160, Math.min(520, dragStartRef.current.startHeight + delta));
        onChangeHeight(next);
      };

      const onUp = () => {
        setDragging(false);
        dragStartRef.current = null;
        window.removeEventListener('mousemove', onMove);
        window.removeEventListener('mouseup', onUp);
      };

      window.addEventListener('mousemove', onMove);
      window.addEventListener('mouseup', onUp);
    },
    [height, onChangeHeight]
  );

  // Fetch global diagnostics
  useEffect(() => {
    if (!open) return;
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getDiagnostics(
        {
          rule_code: ruleCode || undefined,
          severity: severity || undefined,
          ministry: ministry || undefined,
          fiscal_year: fiscalYear ?? undefined,
          q: debouncedQuery || undefined,
          limit,
          offset,
        },
        controller.signal
      )
      .then((res) => setData(res))
      .catch((err) => {
        if (err?.name !== 'AbortError') {
          setError(err?.message || '診断データの取得に失敗しました');
        }
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [open, ruleCode, severity, ministry, fiscalYear, debouncedQuery, offset]);

  // Fetch active target diagnostics
  const activeTargetType =
    activeTab?.kind === 'project'
      ? 'project'
      : activeTab?.kind === 'recipient'
        ? 'recipient'
        : activeTab?.kind === 'speech'
          ? 'speech'
          : null;
  const activeTargetId = activeTargetType ? activeTab?.id || null : null;

  useEffect(() => {
    if (!open || !activeTargetType || !activeTargetId) {
      setActiveTargetData(null);
      return;
    }
    const controller = new AbortController();
    setActiveTargetLoading(true);
    api
      .getDiagnostics(
        {
          target_type: activeTargetType,
          target_id: activeTargetId,
          fiscal_year: activeTab?.fiscalYear ?? undefined,
          limit: 100,
        },
        controller.signal
      )
      .then((res) => setActiveTargetData(res))
      .catch(() => {})
      .finally(() => setActiveTargetLoading(false));

    return () => controller.abort();
  }, [open, activeTargetType, activeTargetId, activeTab?.fiscalYear]);

  if (!open) return null;

  const handleJump = (item: DiagnosticItem, e: React.MouseEvent) => {
    const toSide = e.metaKey || e.ctrlKey;
    if (item.target_type === 'recipient') {
      onNavigate(
        {
          kind: 'recipient',
          id: item.target_id,
          title: item.project_name || item.target_id,
          fiscalYear: item.fiscal_year || null,
        },
        toSide
      );
      return;
    }
    if (item.target_type === 'speech') {
      onNavigate({ kind: 'speech', id: item.target_id, title: item.title }, toSide);
      return;
    }
    // Default: RS Project (open Money Call Graph directly for DEEP_SUBCONTRACT!)
    onNavigate(
      {
        kind: 'project',
        id: item.target_id,
        title: item.project_name || `事業 #${item.target_id}`,
        fiscalYear: item.fiscal_year || null,
        subMode: item.rule_code === 'DEEP_SUBCONTRACT' ? 'graph' : 'overview',
      },
      toSide
    );
  };

  const ruleKeys = Array.from(
    new Set([...KNOWN_RULES, ...Object.keys(data?.counts_by_rule || {})])
  );

  return (
    <section
      className="shrink-0 flex flex-col border-t select-none"
      style={{
        height: `${height}px`,
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
      data-testid="problems-drawer"
    >
      {/* Top Vertical Resize Handle */}
      <div
        onMouseDown={handleResizeStart}
        className={`resize-handle-v ${dragging ? 'dragging' : ''}`}
      />

      {/* Drawer Tab Header */}
      <div
        className="h-8 px-3 border-b flex items-center justify-between gap-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center gap-1 min-w-0">
          <button
            type="button"
            onClick={() => setScopeTab('all')}
            className="h-7 px-2.5 rounded-t text-[11px] font-semibold inline-flex items-center gap-1.5 cursor-pointer border-b-2 transition-colors"
            style={{
              borderBottomColor:
                scopeTab === 'all' ? 'var(--accent-primary)' : 'transparent',
              color: scopeTab === 'all' ? 'var(--text-primary)' : 'var(--text-muted)',
            }}
          >
            <span>財政・行政健全性 Linter</span>
            {data && (
              <span
                className="font-mono-ide text-[10px] px-1.5 rounded-full"
                style={{
                  backgroundColor: 'var(--bg-hover)',
                  color: 'var(--text-secondary)',
                }}
              >
                {formatNumber(data.total)}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => setScopeTab('active')}
            className="h-7 px-2.5 rounded-t text-[11px] font-semibold inline-flex items-center gap-1.5 cursor-pointer border-b-2 transition-colors"
            style={{
              borderBottomColor:
                scopeTab === 'active' ? 'var(--accent-primary)' : 'transparent',
              color: scopeTab === 'active' ? 'var(--text-primary)' : 'var(--text-muted)',
            }}
          >
            <span>開いている対象の警告</span>
            <span
              className="font-mono-ide text-[10px] px-1.5 rounded-full"
              style={{
                backgroundColor:
                  (activeTargetData?.total ?? 0) > 0 ? 'var(--note-amber-bg)' : 'var(--bg-hover)',
                color:
                  (activeTargetData?.total ?? 0) > 0 ? 'var(--note-amber)' : 'var(--text-muted)',
              }}
            >
              {activeTargetData?.total ?? 0}
            </span>
          </button>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <span className="hidden md:inline text-[10px]" style={{ color: 'var(--text-muted)' }}>
            クリックで該当事業へジャンプ · ⌘+Click で分割表示
          </span>
          <kbd
            className="hidden sm:inline font-mono-ide text-[10px] px-1.5 py-0.2 rounded border"
            style={{
              backgroundColor: 'var(--bg-canvas)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-muted)',
            }}
          >
            ⌘J
          </kbd>
          <button
            type="button"
            onClick={onClose}
            title="問題パネルを閉じる (⌘J)"
            className="p-1 rounded hover:bg-white/10 cursor-pointer"
            style={{ color: 'var(--text-muted)' }}
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {scopeTab === 'active' ? (
        <div className="flex-1 overflow-y-auto">
          {!activeTargetId ? (
            <div
              className="h-full flex items-center justify-center text-xs"
              style={{ color: 'var(--text-muted)' }}
            >
              行政事業や法人タブを開くと、その対象に紐づく健全性診断が表示されます
            </div>
          ) : activeTargetLoading && !activeTargetData ? (
            <div
              className="h-full flex items-center justify-center gap-2 text-xs"
              style={{ color: 'var(--text-muted)' }}
            >
              <Loader2 className="w-4 h-4 animate-spin" />
              <span>対象の診断結果を取得中…</span>
            </div>
          ) : !activeTargetData || activeTargetData.items.length === 0 ? (
            <div
              className="py-8 flex items-center justify-center gap-2 text-xs"
              style={{ color: 'var(--note-emerald)' }}
            >
              <CheckCircle2 className="w-4 h-4" />
              <span>この対象では Linter 警告は検出されていません</span>
            </div>
          ) : (
            <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
              {activeTargetData.items.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={(e) => handleJump(item, e)}
                  className="w-full text-left px-3 py-2 flex items-start gap-2.5 text-xs hover:bg-white/5 cursor-pointer"
                  style={{ borderColor: 'var(--border-subtle)' }}
                >
                  <div className="mt-0.5">
                    <SeverityIcon severity={item.severity} />
                  </div>
                  <div className="flex-1 min-w-0 space-y-0.5">
                    <div className="flex items-center gap-1.5 flex-wrap">
                      <span
                        className="font-mono-ide text-[10px] px-1.5 py-0.2 rounded font-semibold"
                        style={{
                          backgroundColor: 'var(--bg-hover)',
                          color: 'var(--accent-primary)',
                        }}
                      >
                        {item.rule_code}
                      </span>
                      <span className="font-semibold" style={{ color: 'var(--text-primary)' }}>
                        {item.title}
                      </span>
                    </div>
                    {item.detail && (
                      <div className="text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                        {item.detail}
                      </div>
                    )}
                  </div>
                  <span
                    className="font-mono-ide text-[10px] shrink-0"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    FY{item.fiscal_year}
                  </span>
                </button>
              ))}
            </div>
          )}
        </div>
      ) : (
        <div className="flex-1 flex flex-col min-h-0 overflow-hidden">
          {/* Filter Toolbar */}
          <div
            className="px-3 py-1.5 border-b space-y-1.5 shrink-0"
            style={{
              backgroundColor: 'var(--bg-gutter)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            <div className="flex items-center gap-2 flex-wrap">
              <div className="relative w-52">
                <Search
                  className="w-3.5 h-3.5 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
                  style={{ color: 'var(--text-muted)' }}
                />
                <input
                  type="text"
                  value={searchInput}
                  onChange={(e) => setSearchInput(e.target.value)}
                  placeholder="事業名・警告詳細で絞り込み…"
                  className="w-full h-6 pl-7 pr-6 rounded border text-[11px] outline-none"
                  style={{
                    backgroundColor: 'var(--bg-input)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-primary)',
                  }}
                />
                {searchInput && (
                  <button
                    type="button"
                    onClick={() => setSearchInput('')}
                    className="absolute right-1.5 top-1/2 -translate-y-1/2 cursor-pointer"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <X className="w-3 h-3" />
                  </button>
                )}
              </div>

              {/* Severity pills */}
              <div className="flex items-center gap-1">
                {(
                  [
                    ['', '全重要度'],
                    ['error', `Error (${data?.counts_by_severity?.error ?? 0})`],
                    ['warning', `Warn (${data?.counts_by_severity?.warning ?? 0})`],
                    ['info', `Info (${data?.counts_by_severity?.info ?? 0})`],
                  ] as const
                ).map(([val, label]) => (
                  <button
                    key={val || 'all'}
                    type="button"
                    onClick={() => {
                      setSeverity(val);
                      setOffset(0);
                    }}
                    className="h-6 px-2 rounded border text-[10.5px] cursor-pointer font-mono-ide"
                    style={{
                      backgroundColor: severity === val ? 'var(--bg-active)' : 'var(--bg-canvas)',
                      borderColor:
                        severity === val ? 'var(--accent-primary)' : 'var(--border-subtle)',
                      color: severity === val ? 'var(--text-primary)' : 'var(--text-muted)',
                    }}
                  >
                    {label}
                  </button>
                ))}
              </div>

              {/* Ministry selector */}
              {ministries.length > 0 && (
                <select
                  value={ministry}
                  onChange={(e) => {
                    setMinistry(e.target.value);
                    setOffset(0);
                  }}
                  className="h-6 px-2 rounded border text-[11px] outline-none cursor-pointer max-w-[150px]"
                  style={{
                    backgroundColor: 'var(--bg-input)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-primary)',
                  }}
                >
                  <option value="">全省庁</option>
                  {ministries.map((m) => (
                    <option key={m} value={m}>
                      {m}
                    </option>
                  ))}
                </select>
              )}

              {/* Pagination */}
              {data && (
                <div className="ml-auto flex items-center gap-1.5 font-mono-ide text-[10.5px]">
                  <span style={{ color: 'var(--text-muted)' }}>
                    {data.total === 0
                      ? '0件'
                      : `${formatNumber(offset + 1)}–${formatNumber(
                          Math.min(offset + limit, data.total)
                        )} / ${formatNumber(data.total)}件`}
                  </span>
                  <button
                    type="button"
                    disabled={offset === 0 || loading}
                    onClick={() => setOffset((o) => Math.max(0, o - limit))}
                    className="p-0.5 rounded border disabled:opacity-30 cursor-pointer"
                    style={{
                      backgroundColor: 'var(--bg-canvas)',
                      borderColor: 'var(--border-default)',
                      color: 'var(--text-secondary)',
                    }}
                  >
                    <ChevronLeft className="w-3.5 h-3.5" />
                  </button>
                  <button
                    type="button"
                    disabled={offset + limit >= data.total || loading}
                    onClick={() => setOffset((o) => o + limit)}
                    className="p-0.5 rounded border disabled:opacity-30 cursor-pointer"
                    style={{
                      backgroundColor: 'var(--bg-canvas)',
                      borderColor: 'var(--border-default)',
                      color: 'var(--text-secondary)',
                    }}
                  >
                    <ChevronRight className="w-3.5 h-3.5" />
                  </button>
                </div>
              )}
            </div>

            {/* Rule Filter Chips */}
            <div className="flex items-center gap-1 overflow-x-auto pb-0.5">
              <button
                type="button"
                onClick={() => {
                  setRuleCode('');
                  setOffset(0);
                }}
                className="px-2 py-0.5 rounded-full border text-[10px] whitespace-nowrap shrink-0 cursor-pointer"
                style={{
                  backgroundColor: !ruleCode ? 'var(--bg-active)' : 'var(--bg-canvas)',
                  borderColor: !ruleCode ? 'var(--accent-primary)' : 'var(--border-subtle)',
                  color: !ruleCode ? 'var(--text-primary)' : 'var(--text-muted)',
                }}
              >
                全ルール
              </button>
              {ruleKeys.map((code) => {
                const count = data?.counts_by_rule?.[code] ?? 0;
                const active = ruleCode === code;
                return (
                  <button
                    key={code}
                    type="button"
                    onClick={() => {
                      setRuleCode(active ? '' : code);
                      setOffset(0);
                    }}
                    className="px-2 py-0.5 rounded-full border text-[10px] whitespace-nowrap shrink-0 cursor-pointer font-mono-ide inline-flex items-center gap-1"
                    style={{
                      backgroundColor: active ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
                      borderColor: active ? 'var(--accent-ref-border)' : 'var(--border-subtle)',
                      color: active ? 'var(--accent-ref)' : 'var(--text-secondary)',
                    }}
                  >
                    <span>{code}</span>
                    <span className="opacity-75">
                      {getRuleLabel(code)} ({formatNumber(count)})
                    </span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Diagnostics Table */}
          <div className="flex-1 overflow-y-auto">
            {error ? (
              <div className="py-8 text-center text-xs" style={{ color: 'var(--note-rose)' }}>
                {error}
              </div>
            ) : loading && !data ? (
              <div
                className="py-8 flex items-center justify-center gap-2 text-xs"
                style={{ color: 'var(--text-muted)' }}
              >
                <Loader2 className="w-4 h-4 animate-spin" />
                <span>財政・行政健全性 Linter を読み込み中…</span>
              </div>
            ) : !data || data.items.length === 0 ? (
              <div className="py-8 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                条件に一致する Linter 警告はありません
              </div>
            ) : (
              <table className="w-full text-left border-collapse text-[11.5px]">
                <thead
                  className="sticky top-0 z-10 text-[10px] uppercase tracking-wider border-b"
                  style={{
                    backgroundColor: 'var(--bg-surface)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-muted)',
                  }}
                >
                  <tr>
                    <th className="py-1.5 pl-3 pr-2 w-8">種別</th>
                    <th className="py-1.5 px-2 w-[150px]">ルール</th>
                    <th className="py-1.5 px-2 w-[250px]">所管・事業</th>
                    <th className="py-1.5 px-2">診断内容・詳細</th>
                    <th className="py-1.5 pl-2 pr-3 w-[72px] text-right">年度</th>
                  </tr>
                </thead>
                <tbody className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                  {data.items.map((item) => (
                    <tr
                      key={item.id}
                      onClick={(e) => handleJump(item, e)}
                      className="hover:bg-white/5 cursor-pointer transition-colors"
                      style={{ borderColor: 'var(--border-subtle)' }}
                    >
                      <td className="py-1.5 pl-3 pr-2 align-middle">
                        <SeverityIcon severity={item.severity} />
                      </td>
                      <td className="py-1.5 px-2 align-middle">
                        <span
                          className="inline-block font-mono-ide px-1.5 py-0.5 rounded text-[10px] font-semibold whitespace-nowrap"
                          style={{
                            backgroundColor: 'var(--bg-hover)',
                            color: 'var(--accent-primary)',
                          }}
                        >
                          {item.rule_code}
                        </span>
                      </td>
                      <td className="py-1.5 px-2 align-middle max-w-[250px]">
                        <div className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                          {item.project_name || item.target_id}
                        </div>
                        <div className="text-[10px] truncate" style={{ color: 'var(--text-muted)' }}>
                          {item.ministry || item.target_type} · #{item.target_id}
                        </div>
                      </td>
                      <td className="py-1.5 px-2 align-middle max-w-0">
                        <div className="truncate font-medium" style={{ color: 'var(--text-primary)' }}>
                          {item.title}
                        </div>
                        {item.detail && (
                          <div className="text-[10.5px] truncate" style={{ color: 'var(--text-muted)' }}>
                            {item.detail}
                          </div>
                        )}
                      </td>
                      <td
                        className="py-1.5 pl-2 pr-3 align-middle text-right font-mono-ide text-[10.5px]"
                        style={{ color: 'var(--text-muted)' }}
                      >
                        {item.fiscal_year ? `FY${item.fiscal_year}` : '—'}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </div>
        </div>
      )}
    </section>
  );
}
