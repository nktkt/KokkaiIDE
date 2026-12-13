import { useEffect, useState } from 'react';
import {
  CheckCircle2,
  ExternalLink,
  FileQuestion,
  FolderTree,
  Loader2,
  StickyNote,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, QuestionDetailResponse } from '../../types/api';
import { formatDateShort } from '../../utils/format';

interface QuestionViewerProps {
  questionId: string;
  onLoadedDetail?: (detail: QuestionDetailResponse) => void;
  onQuickAddNote: (quoteText: string, anchorLine: number) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function QuestionViewer({
  questionId,
  onLoadedDetail,
  onQuickAddNote,
  onNavigate,
}: QuestionViewerProps) {
  const [data, setData] = useState<QuestionDetailResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [layoutMode, setLayoutMode] = useState<'split' | 'stacked'>('split');

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getQuestionDetail(questionId, controller.signal)
      .then((res) => {
        setData(res);
        onLoadedDetail?.(res);
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '質問主意書の取得に失敗しました');
      })
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [questionId]);

  if (loading && !data) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>質問主意書・答弁書を読み込み中…</span>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="p-8 text-center text-xs" style={{ color: 'var(--note-rose)' }}>
        {error || '質問主意書が見つかりません'}
      </div>
    );
  }

  const q = data.question;

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full overflow-hidden">
      {/* Header */}
      <div
        className="px-4 py-3 border-b space-y-2 shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-2 flex-wrap text-[11px]">
            <span
              className="px-2 py-0.5 rounded font-mono-ide font-semibold"
              style={{ backgroundColor: 'var(--accent-question-bg)', color: 'var(--accent-question)' }}
            >
              {q.house} 第{q.session_number}回国会 質問第{q.question_number}号
            </span>
            <span style={{ color: 'var(--text-secondary)' }}>
              提出者: <strong>{q.submitter}</strong>
              {q.submitter_group ? ` (${q.submitter_group})` : ''}
            </span>
            <span className="font-mono-ide" style={{ color: 'var(--text-muted)' }}>
              提出 {formatDateShort(q.submitted_date)}
              {q.answered_date ? ` → 答弁 ${formatDateShort(q.answered_date)}` : ''}
            </span>
          </div>

          <div className="flex items-center gap-1.5 text-[11px]">
            <button
              type="button"
              onClick={() => setLayoutMode((m) => (m === 'split' ? 'stacked' : 'split'))}
              className="h-6 px-2 rounded border cursor-pointer"
              style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
            >
              {layoutMode === 'split' ? '左右並列' : '上下表示'}
            </button>
            <button
              type="button"
              onClick={() => onQuickAddNote(q.title, 1)}
              className="h-6 px-2 rounded border inline-flex items-center gap-1 cursor-pointer"
              style={{ borderColor: 'var(--border-default)', color: 'var(--note-amber)' }}
            >
              <StickyNote className="w-3 h-3" />
              メモ
            </button>
            {q.source_url && (
              <a
                href={q.source_url}
                target="_blank"
                rel="noopener noreferrer"
                className="h-6 px-2 rounded border inline-flex items-center gap-1"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ExternalLink className="w-3 h-3" />
                原文
              </a>
            )}
          </div>
        </div>

        <div className="flex items-center gap-2">
          <FileQuestion className="w-4 h-4 shrink-0" style={{ color: 'var(--accent-question)' }} />
          <h1 className="text-base font-bold leading-snug">{q.title}</h1>
        </div>

        {data.related_projects.length > 0 && (
          <div className="flex items-center gap-1.5 flex-wrap pt-0.5">
            {data.related_projects.map((rp) => (
              <button
                key={`${rp.target_id}-${rp.fiscal_year}`}
                type="button"
                onClick={(e) =>
                  onNavigate(
                    {
                      kind: 'project',
                      id: rp.target_id,
                      title: rp.ref_label,
                      fiscalYear: rp.fiscal_year,
                    },
                    e.metaKey || e.ctrlKey
                  )
                }
                className="inline-flex items-center gap-1 px-2 py-0.5 rounded border text-[11px] cursor-pointer"
                style={{
                  backgroundColor: 'var(--accent-ref-bg)',
                  borderColor: 'var(--accent-ref-border)',
                  color: 'var(--accent-primary)',
                }}
              >
                <FolderTree className="w-3 h-3" />
                {rp.ref_label}
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Question + Cabinet Answer Panels */}
      <div
        className={`flex-1 overflow-y-auto p-4 grid gap-4 ${
          layoutMode === 'split' ? 'grid-cols-1 lg:grid-cols-2' : 'grid-cols-1'
        }`}
      >
        <section
          className="rounded-xl border flex flex-col overflow-hidden"
          style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
        >
          <div
            className="px-3.5 py-2 border-b text-xs font-bold flex items-center justify-between"
            style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
          >
            <span style={{ color: 'var(--accent-question)' }}>質問主意書 本文</span>
            <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
              {formatDateShort(q.submitted_date)}
            </span>
          </div>
          <div className="p-4 text-[13.5px] kokkai-prose whitespace-pre-wrap flex-1">
            {q.question_text || '（本文テキストなし）'}
          </div>
        </section>

        <section
          className="rounded-xl border flex flex-col overflow-hidden"
          style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
        >
          <div
            className="px-3.5 py-2 border-b text-xs font-bold flex items-center justify-between"
            style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
          >
            <span className="inline-flex items-center gap-1.5" style={{ color: 'var(--note-emerald)' }}>
              <CheckCircle2 className="w-3.5 h-3.5" />
              内閣答弁書 本文
            </span>
            <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
              {q.answered_date ? formatDateShort(q.answered_date) : '答弁待機中'}
            </span>
          </div>
          <div className="p-4 text-[13.5px] kokkai-prose whitespace-pre-wrap flex-1">
            {q.answer_text || '（答弁書はまだ登録されていません）'}
          </div>
        </section>
      </div>
    </div>
  );
}
