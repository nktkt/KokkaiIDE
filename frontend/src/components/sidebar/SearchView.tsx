import { useEffect, useRef, useState } from 'react';
import {
  Building2,
  ChevronLeft,
  ChevronRight,
  FileQuestion,
  FolderTree,
  Landmark,
  Loader2,
  Search,
  Wallet,
  X,
  Zap,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, SearchResponse, SearchScope } from '../../types/api';
import { formatDateShort, formatNumber, formatRate, formatYen } from '../../utils/format';
import { HighlightSnippet } from '../common/HighlightSnippet';

interface SearchViewProps {
  fiscalYear: number | null;
  focusTrigger: number;
  externalQuery: string | null;
  externalQuerySignal: number;
  onSearchExecuted?: (q: string) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

const SCOPE_TABS: Array<{ id: SearchScope; label: string }> = [
  { id: 'all', label: 'すべて' },
  { id: 'projects', label: '行政事業' },
  { id: 'speeches', label: '国会発言' },
  { id: 'recipients', label: '支出先法人' },
  { id: 'questions', label: '質問主意書' },
  { id: 'budgets', label: '予算書' },
];

export function SearchView({
  fiscalYear,
  focusTrigger,
  externalQuery,
  externalQuerySignal,
  onSearchExecuted,
  onNavigate,
}: SearchViewProps) {
  const [queryInput, setQueryInput] = useState('');
  const [submittedQ, setSubmittedQ] = useState('');
  const [scope, setScope] = useState<SearchScope>('all');
  const [offset, setOffset] = useState(0);
  const limit = scope === 'all' ? 8 : 25;

  const [res, setRes] = useState<SearchResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (focusTrigger > 0) {
      setTimeout(() => inputRef.current?.focus(), 20);
    }
  }, [focusTrigger]);

  useEffect(() => {
    if (externalQuerySignal > 0 && externalQuery !== null) {
      setQueryInput(externalQuery);
      setSubmittedQ(externalQuery.trim());
      setOffset(0);
    }
  }, [externalQuerySignal, externalQuery]);

  // Debounce live search
  useEffect(() => {
    const t = setTimeout(() => {
      const next = queryInput.trim();
      setSubmittedQ(next);
      setOffset(0);
    }, 240);
    return () => clearTimeout(t);
  }, [queryInput]);

  useEffect(() => {
    if (!submittedQ) {
      setRes(null);
      setError(null);
      setLoading(false);
      return;
    }

    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .search(
        {
          q: submittedQ,
          scope,
          fiscal_year: fiscalYear ?? undefined,
          limit,
          offset,
        },
        controller.signal
      )
      .then((data) => {
        setRes(data);
        if (offset === 0) onSearchExecuted?.(submittedQ);
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '検索に失敗しました');
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [submittedQ, scope, fiscalYear, limit, offset]);

  const singleScopeTotal =
    scope === 'all' ? res?.total ?? 0 : res?.totals?.[scope] ?? 0;

  return (
    <div className="flex flex-col h-full min-h-0">
      <div
        className="p-2.5 border-b space-y-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center justify-between">
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: 'var(--accent-primary)' }}
          >
            PGroonga 横断全文検索
          </span>
          {res && (
            <span
              className="inline-flex items-center gap-0.5 font-mono-ide text-[10px]"
              style={{ color: 'var(--diff-add-text)' }}
            >
              <Zap className="w-2.5 h-2.5" />
              {res.latency_ms}ms · {formatNumber(res.total)}件
            </span>
          )}
        </div>

        <div className="relative">
          <Search
            className="w-3.5 h-3.5 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
            style={{ color: 'var(--text-muted)' }}
          />
          <input
            ref={inputRef}
            type="text"
            value={queryInput}
            onChange={(e) => setQueryInput(e.target.value)}
            placeholder="キーワード入力（例: デジタル 再委託 基金）"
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

        {/* Scope Tabs */}
        <div className="flex items-center gap-1 flex-wrap">
          {SCOPE_TABS.map((tab) => {
            const active = scope === tab.id;
            const count =
              tab.id === 'all' ? res?.total : res?.totals?.[tab.id];
            return (
              <button
                key={tab.id}
                type="button"
                onClick={() => {
                  setScope(tab.id);
                  setOffset(0);
                }}
                className="px-2 py-0.5 rounded border text-[10.5px] font-medium cursor-pointer transition-colors"
                style={{
                  backgroundColor: active ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
                  borderColor: active ? 'var(--accent-ref-border)' : 'var(--border-subtle)',
                  color: active ? 'var(--accent-primary)' : 'var(--text-secondary)',
                }}
              >
                {tab.label}
                {res && count !== undefined && (
                  <span className="ml-1 font-mono-ide text-[9.5px] opacity-80">
                    {formatNumber(count)}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        {/* Single-scope pagination */}
        {scope !== 'all' && res && singleScopeTotal > limit && (
          <div className="flex items-center justify-between text-[10px] font-mono-ide">
            <span style={{ color: 'var(--text-muted)' }}>
              {offset + 1}–{Math.min(offset + limit, singleScopeTotal)} / {formatNumber(singleScopeTotal)}
            </span>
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
                disabled={offset + limit >= singleScopeTotal || loading}
                onClick={() => setOffset((o) => o + limit)}
                className="p-0.5 rounded border disabled:opacity-30 cursor-pointer"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Results Body */}
      <div className="flex-1 overflow-y-auto p-2 space-y-3">
        {!submittedQ ? (
          <div className="py-12 px-3 text-center space-y-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Search className="w-6 h-6 mx-auto opacity-50" />
            <div>行政事業・国会発言・支出先法人・質問主意書・予算書を日本語 PGroonga で横断検索できます</div>
            <div className="text-[10.5px] opacity-80">⌘+Click で右ペイン分割表示</div>
          </div>
        ) : loading && !res ? (
          <div className="py-10 flex flex-col items-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>PGroonga 全文検索を実行中…</span>
          </div>
        ) : error ? (
          <div className="p-2 text-xs" style={{ color: 'var(--note-rose)' }}>
            {error}
          </div>
        ) : !res || res.total === 0 ? (
          <div className="py-10 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
            「{submittedQ}」に一致する結果はありません
          </div>
        ) : (
          <>
            {/* Projects */}
            {res.results.projects.length > 0 && (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1 text-[10.5px] font-semibold" style={{ color: 'var(--accent-primary)' }}>
                  <span className="inline-flex items-center gap-1">
                    <FolderTree className="w-3 h-3" />
                    行政事業 ({formatNumber(res.totals.projects)})
                  </span>
                  {scope === 'all' && res.totals.projects > res.results.projects.length && (
                    <button
                      type="button"
                      onClick={() => setScope('projects')}
                      className="hover:underline cursor-pointer text-[10px]"
                    >
                      すべて見る →
                    </button>
                  )}
                </div>
                {res.results.projects.map((p) => (
                  <button
                    key={`${p.fiscal_year}:${p.project_id}`}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'project',
                          id: p.project_id,
                          title: p.project_name,
                          fiscalYear: p.fiscal_year,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-1"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="text-xs font-semibold leading-snug" style={{ color: 'var(--text-primary)' }}>
                      {p.project_name}
                    </div>
                    <div className="flex items-center justify-between text-[10px] font-mono-ide" style={{ color: 'var(--text-muted)' }}>
                      <span className="truncate">
                        FY{p.fiscal_year} · {p.ministry}
                      </span>
                      <span style={{ color: 'var(--accent-budget)' }}>
                        {formatYen(p.total_budget)} ({formatRate(p.execution_rate)})
                      </span>
                    </div>
                    {p.snippet_html && (
                      <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                        <HighlightSnippet html={p.snippet_html} />
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}

            {/* Speeches */}
            {res.results.speeches.length > 0 && (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1 text-[10.5px] font-semibold" style={{ color: 'var(--accent-diet)' }}>
                  <span className="inline-flex items-center gap-1">
                    <Landmark className="w-3 h-3" />
                    国会発言 ({formatNumber(res.totals.speeches)})
                  </span>
                  {scope === 'all' && res.totals.speeches > res.results.speeches.length && (
                    <button
                      type="button"
                      onClick={() => setScope('speeches')}
                      className="hover:underline cursor-pointer text-[10px]"
                    >
                      すべて見る →
                    </button>
                  )}
                </div>
                {res.results.speeches.map((s) => (
                  <button
                    key={s.speech_id}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'speech',
                          id: s.speech_id,
                          title: `${s.speaker} (${s.meeting_name})`,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-1"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="flex items-center justify-between gap-1 text-xs">
                      <span className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                        {s.speaker}
                      </span>
                      <span className="font-mono-ide text-[10px] shrink-0" style={{ color: 'var(--text-muted)' }}>
                        {formatDateShort(s.meeting_date)}
                      </span>
                    </div>
                    <div className="text-[10px]" style={{ color: 'var(--accent-diet)' }}>
                      {s.house} 第{s.session_number}回 {s.meeting_name}
                      {s.speaker_group ? ` · ${s.speaker_group}` : ''}
                    </div>
                    {s.snippet_html && (
                      <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                        <HighlightSnippet html={s.snippet_html} />
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}

            {/* Recipients */}
            {res.results.recipients.length > 0 && (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1 text-[10.5px] font-semibold" style={{ color: 'var(--accent-recipient)' }}>
                  <span className="inline-flex items-center gap-1">
                    <Building2 className="w-3 h-3" />
                    支出先法人 ({formatNumber(res.totals.recipients)})
                  </span>
                  {scope === 'all' && res.totals.recipients > res.results.recipients.length && (
                    <button
                      type="button"
                      onClick={() => setScope('recipients')}
                      className="hover:underline cursor-pointer text-[10px]"
                    >
                      すべて見る →
                    </button>
                  )}
                </div>
                {res.results.recipients.map((r) => (
                  <button
                    key={r.corporate_number}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'recipient',
                          id: r.corporate_number,
                          title: r.recipient_name,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-1"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                        {r.recipient_name}
                      </span>
                      <span className="font-mono-ide text-[10.5px] shrink-0" style={{ color: 'var(--accent-budget)' }}>
                        {formatYen(r.total_amount)}
                      </span>
                    </div>
                    <div className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                      {r.corporate_number} · {r.ministry_count}省庁 {r.project_count}事業
                    </div>
                    {r.snippet_html && (
                      <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                        <HighlightSnippet html={r.snippet_html} />
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}

            {/* Questions */}
            {res.results.questions.length > 0 && (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1 text-[10.5px] font-semibold" style={{ color: 'var(--accent-question)' }}>
                  <span className="inline-flex items-center gap-1">
                    <FileQuestion className="w-3 h-3" />
                    質問主意書 ({formatNumber(res.totals.questions)})
                  </span>
                  {scope === 'all' && res.totals.questions > res.results.questions.length && (
                    <button
                      type="button"
                      onClick={() => setScope('questions')}
                      className="hover:underline cursor-pointer text-[10px]"
                    >
                      すべて見る →
                    </button>
                  )}
                </div>
                {res.results.questions.map((q) => (
                  <button
                    key={q.question_id}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        { kind: 'question', id: q.question_id, title: q.title },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-1"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="text-xs font-semibold line-clamp-2" style={{ color: 'var(--text-primary)' }}>
                      {q.title}
                    </div>
                    <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                      {q.house} 第{q.session_number}回 #{q.question_number} · {q.submitter}
                    </div>
                    {q.snippet_html && (
                      <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                        <HighlightSnippet html={q.snippet_html} />
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}

            {/* Budgets */}
            {res.results.budgets.length > 0 && (
              <div className="space-y-1">
                <div className="flex items-center justify-between px-1 text-[10.5px] font-semibold" style={{ color: 'var(--accent-budget)' }}>
                  <span className="inline-flex items-center gap-1">
                    <Wallet className="w-3 h-3" />
                    財務省予算書 ({formatNumber(res.totals.budgets)})
                  </span>
                  {scope === 'all' && res.totals.budgets > res.results.budgets.length && (
                    <button
                      type="button"
                      onClick={() => setScope('budgets')}
                      className="hover:underline cursor-pointer text-[10px]"
                    >
                      すべて見る →
                    </button>
                  )}
                </div>
                {res.results.budgets.map((b) => (
                  <button
                    key={b.id}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'budgets',
                          id: `budgets-${b.fiscal_year}`,
                          title: `財務省予算書 FY${b.fiscal_year}`,
                          fiscalYear: b.fiscal_year,
                          budgetMinistry: b.ministry,
                          budgetQuery: b.item_name,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-1"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="flex items-center justify-between gap-2 text-xs">
                      <span className="font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                        {b.item_name}
                      </span>
                      <span className="font-mono-ide text-[10.5px] shrink-0" style={{ color: 'var(--accent-budget)' }}>
                        {formatYen(b.amount)}
                      </span>
                    </div>
                    <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                      FY{b.fiscal_year} · {b.ministry} · {b.account_type}
                    </div>
                    {b.snippet_html && (
                      <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                        <HighlightSnippet html={b.snippet_html} />
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );
}
