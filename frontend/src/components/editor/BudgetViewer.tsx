import { useEffect, useState } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  Loader2,
  Search,
  Wallet,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type { MofBudgetsResponse } from '../../types/api';
import { formatDeltaYen, formatNumber, formatYen } from '../../utils/format';

interface BudgetViewerProps {
  initialFiscalYear: number | null;
  initialMinistry?: string | null;
  initialQuery?: string | null;
}

export function BudgetViewer({
  initialFiscalYear,
  initialMinistry,
  initialQuery,
}: BudgetViewerProps) {
  const [fiscalYear, setFiscalYear] = useState<number | null>(initialFiscalYear);
  const [budgetType, setBudgetType] = useState('');
  const [accountType, setAccountType] = useState('');
  const [ministry, setMinistry] = useState(initialMinistry || '');
  const [qInput, setQInput] = useState(initialQuery || '');
  const [debouncedQ, setDebouncedQ] = useState(initialQuery || '');
  const [offset, setOffset] = useState(0);
  const limit = 100;

  const [data, setData] = useState<MofBudgetsResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (initialFiscalYear !== undefined) setFiscalYear(initialFiscalYear);
    if (initialMinistry !== undefined && initialMinistry !== null) setMinistry(initialMinistry);
    if (initialQuery !== undefined && initialQuery !== null) {
      setQInput(initialQuery);
      setDebouncedQ(initialQuery.trim());
    }
    setOffset(0);
  }, [initialFiscalYear, initialMinistry, initialQuery]);

  useEffect(() => {
    const t = setTimeout(() => {
      setDebouncedQ(qInput.trim());
      setOffset(0);
    }, 240);
    return () => clearTimeout(t);
  }, [qInput]);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getBudgets(
        {
          fiscal_year: fiscalYear ?? undefined,
          budget_type: budgetType || undefined,
          account_type: accountType || undefined,
          ministry: ministry || undefined,
          q: debouncedQ || undefined,
          limit,
          offset,
        },
        controller.signal
      )
      .then((res) => setData(res))
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '予算書データの取得に失敗しました');
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [fiscalYear, budgetType, accountType, ministry, debouncedQ, offset]);

  const totalDiff = (data?.total_amount ?? 0) - (data?.total_prev_amount ?? 0);
  const maxMinAmt = Math.max(1, ...(data?.ministries || []).map((m) => m.amount));

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full overflow-hidden">
      {/* Header & Filters */}
      <div
        className="px-4 py-3 border-b space-y-2.5 shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-2">
            <Wallet className="w-4 h-4" style={{ color: 'var(--accent-budget)' }} />
            <h1 className="text-base font-bold">財務省 予算書ビューア</h1>
            {data?.fiscal_year && (
              <span
                className="px-2 py-0.5 rounded font-mono-ide text-xs font-semibold"
                style={{ backgroundColor: 'var(--accent-budget-bg)', color: 'var(--accent-budget)' }}
              >
                FY{data.fiscal_year}
              </span>
            )}
          </div>

          {data && (
            <div className="flex items-center gap-3 font-mono-ide text-xs">
              <span>
                合計 <strong style={{ color: 'var(--accent-budget)' }}>{formatYen(data.total_amount)}</strong>
              </span>
              <span
                style={{
                  color:
                    totalDiff > 0
                      ? 'var(--diff-add-text)'
                      : totalDiff < 0
                        ? 'var(--diff-del-text)'
                        : 'var(--text-muted)',
                }}
              >
                前年差 {formatDeltaYen(totalDiff)}
              </span>
            </div>
          )}
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <div className="relative w-60">
            <Search
              className="w-3.5 h-3.5 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
              style={{ color: 'var(--text-muted)' }}
            />
            <input
              type="text"
              value={qInput}
              onChange={(e) => setQInput(e.target.value)}
              placeholder="所管・組織・項・目で PGroonga 検索…"
              className="w-full h-7 pl-7 pr-6 rounded-md border text-xs outline-none"
              style={{
                backgroundColor: 'var(--bg-input)',
                borderColor: 'var(--border-default)',
                color: 'var(--text-primary)',
              }}
            />
            {qInput && (
              <button
                type="button"
                onClick={() => setQInput('')}
                className="absolute right-1.5 top-1/2 -translate-y-1/2 cursor-pointer"
                style={{ color: 'var(--text-muted)' }}
              >
                <X className="w-3.5 h-3.5" />
              </button>
            )}
          </div>

          <select
            value={fiscalYear ?? ''}
            onChange={(e) => {
              setFiscalYear(e.target.value ? Number(e.target.value) : null);
              setOffset(0);
            }}
            className="h-7 px-2 rounded border text-xs font-mono-ide outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="">最新年度</option>
            {(data?.available_years || []).map((y) => (
              <option key={y} value={y}>
                FY{y}
              </option>
            ))}
          </select>

          <select
            value={budgetType}
            onChange={(e) => {
              setBudgetType(e.target.value);
              setOffset(0);
            }}
            className="h-7 px-2 rounded border text-xs outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="">全予算種別</option>
            {(data?.budget_types || []).map((t) => (
              <option key={t} value={t}>
                {t}
              </option>
            ))}
          </select>

          <select
            value={accountType}
            onChange={(e) => {
              setAccountType(e.target.value);
              setOffset(0);
            }}
            className="h-7 px-2 rounded border text-xs outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="">全会計区分</option>
            {(data?.account_types || []).map((a) => (
              <option key={a} value={a}>
                {a}
              </option>
            ))}
          </select>

          {ministry && (
            <button
              type="button"
              onClick={() => {
                setMinistry('');
                setOffset(0);
              }}
              className="h-7 px-2 rounded border text-xs inline-flex items-center gap-1 cursor-pointer"
              style={{
                backgroundColor: 'var(--accent-budget-bg)',
                borderColor: 'var(--accent-budget-border)',
                color: 'var(--accent-budget)',
              }}
            >
              <span>所管: {ministry}</span>
              <X className="w-3 h-3" />
            </button>
          )}

          {data && (
            <div className="ml-auto flex items-center gap-1.5 font-mono-ide text-[11px]">
              <span style={{ color: 'var(--text-muted)' }}>
                {formatNumber(data.total)}科目
              </span>
              <button
                type="button"
                disabled={offset === 0 || loading}
                onClick={() => setOffset((o) => Math.max(0, o - limit))}
                className="p-0.5 rounded border disabled:opacity-30 cursor-pointer"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ChevronLeft className="w-3.5 h-3.5" />
              </button>
              <button
                type="button"
                disabled={offset + limit >= data.total || loading}
                onClick={() => setOffset((o) => o + limit)}
                className="p-0.5 rounded border disabled:opacity-30 cursor-pointer"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            </div>
          )}
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-4 space-y-4">
        {loading && !data ? (
          <div className="py-16 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>財務省予算書データベースを読み込み中…</span>
          </div>
        ) : error ? (
          <div className="p-4 text-xs" style={{ color: 'var(--note-rose)' }}>
            {error}
          </div>
        ) : !data || data.items.length === 0 ? (
          <div className="py-16 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
            条件に一致する予算科目データがありません
          </div>
        ) : (
          <>
            {/* Ministry Summary Chips */}
            {data.ministries.length > 0 && (
              <div className="grid grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-2">
                {data.ministries.slice(0, 12).map((m) => {
                  const active = ministry === m.ministry;
                  return (
                    <button
                      key={m.ministry}
                      type="button"
                      onClick={() => {
                        setMinistry(active ? '' : m.ministry);
                        setOffset(0);
                      }}
                      className="text-left p-2.5 rounded-lg border space-y-1 cursor-pointer transition-colors hover:bg-white/5"
                      style={{
                        backgroundColor: active ? 'var(--accent-budget-bg)' : 'var(--bg-surface)',
                        borderColor: active ? 'var(--accent-budget-border)' : 'var(--border-default)',
                      }}
                    >
                      <div className="flex items-center justify-between gap-1 text-xs">
                        <span className="font-semibold truncate">{m.ministry}</span>
                        <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                          {m.item_count}
                        </span>
                      </div>
                      <div className="font-mono-ide text-xs font-bold" style={{ color: 'var(--accent-budget)' }}>
                        {formatYen(m.amount)}
                      </div>
                      <div className="h-1 rounded-full overflow-hidden" style={{ backgroundColor: 'var(--bg-hover)' }}>
                        <div
                          className="h-full rounded-full"
                          style={{
                            width: `${Math.max(3, (m.amount / maxMinAmt) * 100)}%`,
                            backgroundColor: 'var(--accent-budget)',
                          }}
                        />
                      </div>
                    </button>
                  );
                })}
              </div>
            )}

            {/* Line-item Table */}
            <div
              className="rounded-lg border overflow-hidden"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="overflow-x-auto">
                <table className="w-full text-xs border-collapse">
                  <thead>
                    <tr
                      className="text-[10.5px] border-b"
                      style={{
                        backgroundColor: 'var(--bg-gutter)',
                        borderColor: 'var(--border-subtle)',
                        color: 'var(--text-muted)',
                      }}
                    >
                      <th className="text-left px-3 py-2 w-28">所管 / 会計</th>
                      <th className="text-left px-3 py-2">組織・項・目</th>
                      <th className="text-right px-3 py-2 w-28">当年度額</th>
                      <th className="text-right px-3 py-2 w-28">前年度額</th>
                      <th className="text-right px-3 py-2 w-28">増減額</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                    {data.items.map((item) => (
                      <tr key={item.id} className="hover:bg-white/5" style={{ borderColor: 'var(--border-subtle)' }}>
                        <td className="px-3 py-2 align-top">
                          <div className="font-semibold" style={{ color: 'var(--text-primary)' }}>
                            {item.ministry}
                          </div>
                          <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                            {item.account_type} · {item.budget_type}
                          </div>
                        </td>
                        <td className="px-3 py-2 align-top">
                          <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                            {item.item_name}
                            {item.subitem_name && (
                              <span style={{ color: 'var(--text-secondary)' }}> / {item.subitem_name}</span>
                            )}
                          </div>
                          <div className="text-[10.5px] font-mono-ide" style={{ color: 'var(--text-muted)' }}>
                            {item.organization}
                            {item.item_code ? ` · ${item.item_code}` : ''}
                          </div>
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide font-semibold align-top" style={{ color: 'var(--accent-budget)' }}>
                          {formatYen(item.amount)}
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide align-top" style={{ color: 'var(--text-secondary)' }}>
                          {formatYen(item.prev_amount)}
                        </td>
                        <td
                          className="px-3 py-2 text-right font-mono-ide align-top"
                          style={{
                            color:
                              item.diff_amount > 0
                                ? 'var(--diff-add-text)'
                                : item.diff_amount < 0
                                  ? 'var(--diff-del-text)'
                                  : 'var(--text-muted)',
                          }}
                        >
                          {formatDeltaYen(item.diff_amount)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
