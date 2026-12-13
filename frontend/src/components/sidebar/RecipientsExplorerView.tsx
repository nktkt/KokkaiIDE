import { useEffect, useState } from 'react';
import {
  Building2,
  ChevronLeft,
  ChevronRight,
  Loader2,
  Search,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, RecipientsListResponse } from '../../types/api';
import { formatNumber, formatYen } from '../../utils/format';

interface RecipientsExplorerViewProps {
  fiscalYear: number | null;
  ministries: string[];
  activeCorporateNumber: string | null;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function RecipientsExplorerView({
  fiscalYear,
  ministries,
  activeCorporateNumber,
  onNavigate,
}: RecipientsExplorerViewProps) {
  const [qInput, setQInput] = useState('');
  const [debouncedQ, setDebouncedQ] = useState('');
  const [ministry, setMinistry] = useState('');
  const [onlySingleBid, setOnlySingleBid] = useState(false);
  const [sort, setSort] = useState<'amount_desc' | 'projects_desc' | 'single_bid_desc'>(
    'amount_desc'
  );
  const [offset, setOffset] = useState(0);
  const limit = 30;

  const [data, setData] = useState<RecipientsListResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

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
      .getRecipients(
        {
          q: debouncedQ || undefined,
          fiscal_year: fiscalYear ?? undefined,
          ministry: ministry || undefined,
          only_single_bid: onlySingleBid || undefined,
          sort,
          limit,
          offset,
        },
        controller.signal
      )
      .then((res) => setData(res))
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '支出先一覧の取得に失敗しました');
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [debouncedQ, fiscalYear, ministry, onlySingleBid, sort, offset]);

  const total = data?.total ?? 0;

  return (
    <div className="flex flex-col h-full min-h-0">
      <div
        className="p-2.5 border-b space-y-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center justify-between">
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: 'var(--accent-recipient)' }}
          >
            支出先法人 (Find References)
          </span>
          <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
            {formatNumber(total)}社
          </span>
        </div>

        <div className="relative">
          <Search
            className="w-3.5 h-3.5 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
            style={{ color: 'var(--text-muted)' }}
          />
          <input
            type="text"
            value={qInput}
            onChange={(e) => setQInput(e.target.value)}
            placeholder="法人名・13桁法人番号で検索…"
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

        <div className="grid grid-cols-2 gap-1.5">
          <select
            value={ministry}
            onChange={(e) => {
              setMinistry(e.target.value);
              setOffset(0);
            }}
            className="h-6 px-1.5 rounded border text-[11px] outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="">全省庁横断</option>
            {ministries.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>

          <select
            value={sort}
            onChange={(e) => {
              setSort(e.target.value as 'amount_desc' | 'projects_desc' | 'single_bid_desc');
              setOffset(0);
            }}
            className="h-6 px-1.5 rounded border text-[11px] outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="amount_desc">支出総額順</option>
            <option value="projects_desc">事業件数順</option>
            <option value="single_bid_desc">一者応札額順</option>
          </select>
        </div>

        <div className="flex items-center justify-between gap-2">
          <button
            type="button"
            onClick={() => {
              setOnlySingleBid((v) => !v);
              setOffset(0);
            }}
            className="px-2 py-0.5 rounded border text-[10.5px] font-medium cursor-pointer"
            style={{
              backgroundColor: onlySingleBid ? 'var(--note-rose-bg)' : 'var(--bg-canvas)',
              borderColor: onlySingleBid ? 'var(--note-rose-border)' : 'var(--border-default)',
              color: onlySingleBid ? 'var(--note-rose)' : 'var(--text-secondary)',
            }}
          >
            一者応札・随意契約あり
          </button>

          <div className="flex items-center gap-1">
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
              disabled={offset + limit >= total || loading}
              onClick={() => setOffset((o) => o + limit)}
              className="p-0.5 rounded border disabled:opacity-30 cursor-pointer"
              style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
            >
              <ChevronRight className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
        {loading && !data ? (
          <div className="py-10 flex flex-col items-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>支出先法人を集計中…</span>
          </div>
        ) : error ? (
          <div className="p-3 text-xs" style={{ color: 'var(--note-rose)' }}>
            {error}
          </div>
        ) : !data || data.items.length === 0 ? (
          <div className="py-10 text-center text-xs px-3" style={{ color: 'var(--text-muted)' }}>
            条件に一致する支出先法人がありません
          </div>
        ) : (
          data.items.map((item) => {
            const selected = activeCorporateNumber === item.corporate_number;
            const sbPct =
              item.single_bid_ratio !== null ? Math.round(item.single_bid_ratio * 100) : null;
            return (
              <button
                key={item.corporate_number}
                type="button"
                onClick={(e) =>
                  onNavigate(
                    {
                      kind: 'recipient',
                      id: item.corporate_number,
                      title: item.recipient_name,
                      subtitle: `法人番号 ${item.corporate_number}`,
                      fiscalYear,
                    },
                    e.metaKey || e.ctrlKey
                  )
                }
                className="w-full text-left px-2.5 py-2 hover:bg-white/5 cursor-pointer space-y-1"
                style={{
                  backgroundColor: selected ? 'var(--accent-recipient-bg)' : 'transparent',
                  borderLeft: selected
                    ? '2px solid var(--accent-recipient)'
                    : '2px solid transparent',
                }}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-1.5 min-w-0">
                    <Building2
                      className="w-3.5 h-3.5 shrink-0"
                      style={{ color: 'var(--accent-recipient)' }}
                    />
                    <span className="text-xs font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                      {item.recipient_name}
                    </span>
                  </div>
                  <span
                    className="font-mono-ide text-[11px] font-semibold shrink-0"
                    style={{ color: 'var(--accent-budget)' }}
                  >
                    {formatYen(item.total_amount)}
                  </span>
                </div>

                <div className="flex items-center justify-between gap-2 font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                  <span>{item.corporate_number}</span>
                  <span>
                    {item.ministry_count}省庁 · {item.project_count}事業
                  </span>
                </div>

                {sbPct !== null && sbPct > 0 && (
                  <div className="flex items-center gap-1.5 text-[10px]">
                    <div
                      className="flex-1 h-1 rounded-full overflow-hidden"
                      style={{ backgroundColor: 'var(--bg-hover)' }}
                    >
                      <div
                        className="h-full rounded-full"
                        style={{
                          width: `${Math.min(100, sbPct)}%`,
                          backgroundColor: sbPct >= 60 ? 'var(--note-rose)' : 'var(--note-amber)',
                        }}
                      />
                    </div>
                    <span
                      className="font-mono-ide shrink-0"
                      style={{ color: sbPct >= 60 ? 'var(--note-rose)' : 'var(--note-amber)' }}
                    >
                      一者/随契 {sbPct}%
                    </span>
                  </div>
                )}
              </button>
            );
          })
        )}
      </div>
    </div>
  );
}
