import { useEffect, useState } from 'react';
import {
  ExternalLink,
  FolderTree,
  Landmark,
  Link2,
  Loader2,
} from 'lucide-react';
import { api } from '../../api/client';
import type { MeetingDetailResponse, NavTarget } from '../../types/api';
import { formatDateShort } from '../../utils/format';

interface MeetingViewerProps {
  issueId: string;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function MeetingViewer({ issueId, onNavigate }: MeetingViewerProps) {
  const [data, setData] = useState<MeetingDetailResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getMeetingDetail(issueId, controller.signal)
      .then((res) => setData(res))
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '会議録の取得に失敗しました');
      })
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [issueId]);

  if (loading && !data) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>会議全体を読み込み中…</span>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="p-8 text-center text-xs" style={{ color: 'var(--note-rose)' }}>
        {error || '会議データが見つかりません'}
      </div>
    );
  }

  const m = data.meeting;

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full overflow-hidden">
      <div
        className="px-4 py-3 border-b space-y-2 shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-2">
            <Landmark className="w-4 h-4" style={{ color: 'var(--accent-diet)' }} />
            <h1 className="text-base font-bold">
              {m.house} 第{m.session_number}回国会 {m.meeting_name} {m.issue_number}
            </h1>
          </div>
          <div className="flex items-center gap-2 text-xs font-mono-ide">
            <span style={{ color: 'var(--text-muted)' }}>
              {formatDateShort(m.meeting_date)} · {data.speeches.length}発言
            </span>
            {m.meeting_url && (
              <a
                href={m.meeting_url}
                target="_blank"
                rel="noopener noreferrer"
                className="px-2 py-0.5 rounded border inline-flex items-center gap-1 text-[11px]"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ExternalLink className="w-3 h-3" />
                NDL
              </a>
            )}
          </div>
        </div>

        {data.related_projects.length > 0 && (
          <div className="flex items-center gap-1.5 flex-wrap">
            <span className="text-[10.5px] font-semibold" style={{ color: 'var(--text-muted)' }}>
              言及された行政事業:
            </span>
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
                className="inline-flex items-center gap-1 px-2 py-0.5 rounded border text-[11px] cursor-pointer hover:opacity-90"
                style={{
                  backgroundColor: 'var(--accent-ref-bg)',
                  borderColor: 'var(--accent-ref-border)',
                  color: 'var(--accent-primary)',
                }}
              >
                <FolderTree className="w-3 h-3" />
                <span>{rp.ref_label}</span>
                <span className="font-mono-ide text-[10px] opacity-80">×{rp.mention_count}</span>
              </button>
            ))}
          </div>
        )}
      </div>

      <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
        {data.speeches.map((sp) => (
          <button
            key={sp.speech_id}
            type="button"
            onClick={(e) =>
              onNavigate(
                {
                  kind: 'speech',
                  id: sp.speech_id,
                  title: `${sp.speaker || '発言者'} (${m.meeting_name})`,
                },
                e.metaKey || e.ctrlKey
              )
            }
            className="w-full text-left px-4 py-3 hover:bg-white/5 cursor-pointer space-y-1 transition-colors"
            style={{ borderColor: 'var(--border-subtle)' }}
          >
            <div className="flex items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0 flex-wrap">
                <span className="font-mono-ide text-[10.5px] px-1.5 py-0.2 rounded" style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-muted)' }}>
                  #{sp.speech_order}
                </span>
                <span className="text-xs font-bold" style={{ color: 'var(--text-primary)' }}>
                  {sp.speaker || '（発言者不明）'}
                </span>
                {sp.speaker_position && (
                  <span className="text-[11px]" style={{ color: 'var(--accent-diet)' }}>
                    {sp.speaker_position}
                  </span>
                )}
                {sp.speaker_group && (
                  <span className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                    ({sp.speaker_group})
                  </span>
                )}
              </div>
              <div className="flex items-center gap-2 shrink-0 font-mono-ide text-[10.5px]">
                {sp.ref_count > 0 && (
                  <span
                    className="inline-flex items-center gap-0.5 px-1.5 py-0.2 rounded"
                    style={{ backgroundColor: 'var(--accent-ref-bg)', color: 'var(--accent-primary)' }}
                  >
                    <Link2 className="w-2.5 h-2.5" />
                    {sp.ref_count}
                  </span>
                )}
                <span style={{ color: 'var(--text-muted)' }}>{sp.speech_length}字</span>
              </div>
            </div>
            <p className="text-xs line-clamp-2 m-0 leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
              {sp.excerpt}
            </p>
          </button>
        ))}
      </div>
    </div>
  );
}
