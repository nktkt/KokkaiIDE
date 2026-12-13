import { useEffect, useState } from 'react';
import {
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  Clock,
  Loader2,
  Search,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, QuestionsListResponse } from '../../types/api';
import { formatDateShort, formatNumber } from '../../utils/format';
import { HighlightSnippet } from '../common/HighlightSnippet';

interface QuestionsExplorerViewProps {
  activeQuestionId: string | null;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function QuestionsExplorerView({
  activeQuestionId,
  onNavigate,
}: QuestionsExplorerViewProps) {
  const [session, setSession] = useState('');
  const [house, setHouse] = useState('');
  const [qInput, setQInput] = useState('');
  const [debouncedQ, setDebouncedQ] = useState('');
  const [offset, setOffset] = useState(0);
  const limit = 25;

  const [data, setData] = useState<QuestionsListResponse | null>(null);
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
      .getQuestions(
        {
          session: session ? Number(session) : undefined,
          house: house || undefined,
          q: debouncedQ || undefined,
          limit,
          offset,
        },
        controller.signal
      )
      .then((res) => setData(res))
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '質問主意書の取得に失敗しました');
      })
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [session, house, debouncedQ, offset]);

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
            style={{ color: 'var(--accent-question)' }}
          >
            質問主意書・答弁書
          </span>
          <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
            {formatNumber(total)}件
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
            placeholder="件名・提出者・答弁内容を検索…"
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
            value={session}
            onChange={(e) => {
              setSession(e.target.value);
              setOffset(0);
            }}
            className="h-6 px-1.5 rounded border text-[11px] outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="">全回次</option>
            {(data?.sessions || []).map((s) => (
              <option key={s} value={s}>
                第{s}回国会
              </option>
            ))}
          </select>

          <select
            value={house}
            onChange={(e) => {
              setHouse(e.target.value);
              setOffset(0);
            }}
            className="h-6 px-1.5 rounded border text-[11px] outline-none"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            <option value="">衆・参すべて</option>
            <option value="衆議院">衆議院</option>
            <option value="参議院">参議院</option>
          </select>
        </div>

        <div className="flex items-center justify-end gap-1 font-mono-ide text-[10.5px]">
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

      <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
        {loading && !data ? (
          <div className="py-10 flex flex-col items-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>質問主意書を読み込み中…</span>
          </div>
        ) : error ? (
          <div className="p-3 text-xs" style={{ color: 'var(--note-rose)' }}>
            {error}
          </div>
        ) : !data || data.items.length === 0 ? (
          <div className="py-10 text-center text-xs px-3" style={{ color: 'var(--text-muted)' }}>
            質問主意書データがありません
          </div>
        ) : (
          data.items.map((q) => {
            const selected = activeQuestionId === q.question_id;
            return (
              <button
                key={q.question_id}
                type="button"
                onClick={(e) =>
                  onNavigate(
                    {
                      kind: 'question',
                      id: q.question_id,
                      title: q.title,
                      subtitle: `${q.house} 第${q.session_number}回 #${q.question_number}`,
                    },
                    e.metaKey || e.ctrlKey
                  )
                }
                className="w-full text-left px-2.5 py-2 hover:bg-white/5 cursor-pointer space-y-1"
                style={{
                  backgroundColor: selected ? 'var(--accent-question-bg)' : 'transparent',
                  borderLeft: selected
                    ? '2px solid var(--accent-question)'
                    : '2px solid transparent',
                }}
              >
                <div className="flex items-center justify-between gap-1 text-[10px]">
                  <span
                    className="font-mono-ide px-1 rounded"
                    style={{
                      backgroundColor: 'var(--accent-question-bg)',
                      color: 'var(--accent-question)',
                    }}
                  >
                    {q.house} 第{q.session_number}回 #{q.question_number}
                  </span>
                  {q.has_answer ? (
                    <span
                      className="inline-flex items-center gap-0.5 text-[10px]"
                      style={{ color: 'var(--note-emerald)' }}
                    >
                      <CheckCircle2 className="w-2.5 h-2.5" />
                      答弁済
                    </span>
                  ) : (
                    <span
                      className="inline-flex items-center gap-0.5 text-[10px]"
                      style={{ color: 'var(--text-muted)' }}
                    >
                      <Clock className="w-2.5 h-2.5" />
                      未答弁
                    </span>
                  )}
                </div>
                <div
                  className="text-xs font-semibold leading-snug line-clamp-2"
                  style={{ color: 'var(--text-primary)' }}
                >
                  {q.title}
                </div>
                <div className="flex items-center justify-between text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                  <span className="truncate">{q.submitter}</span>
                  <span className="font-mono-ide shrink-0">{formatDateShort(q.submitted_date)}</span>
                </div>
                {q.snippet_html && (
                  <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                    <HighlightSnippet html={q.snippet_html} />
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
