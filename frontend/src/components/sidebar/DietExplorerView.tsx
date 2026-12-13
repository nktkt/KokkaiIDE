import { useEffect, useState } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  Filter,
  Landmark,
  Link2,
  Loader2,
  MessageSquareText,
  Search,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  MeetingsListResponse,
  NavTarget,
  SpeechesListResponse,
} from '../../types/api';
import { formatDateShort, formatNumber } from '../../utils/format';
import { HighlightSnippet } from '../common/HighlightSnippet';

interface DietExplorerViewProps {
  activeSpeechId: string | null;
  activeMeetingId: string | null;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function DietExplorerView({
  activeSpeechId,
  activeMeetingId,
  onNavigate,
}: DietExplorerViewProps) {
  const [viewMode, setViewMode] = useState<'speeches' | 'meetings'>('speeches');
  const [showFilters, setShowFilters] = useState(true);

  const [session, setSession] = useState<string>('');
  const [house, setHouse] = useState<string>('');
  const [meetingName, setMeetingName] = useState<string>('');
  const [speakerGroup, setSpeakerGroup] = useState<string>('');
  const [speaker, setSpeaker] = useState<string>('');
  const [dateFrom, setDateFrom] = useState<string>('');
  const [dateTo, setDateTo] = useState<string>('');
  const [qInput, setQInput] = useState<string>('');
  const [debouncedQ, setDebouncedQ] = useState<string>('');
  const [offset, setOffset] = useState(0);
  const limit = 25;

  const [speechesRes, setSpeechesRes] = useState<SpeechesListResponse | null>(null);
  const [meetingsRes, setMeetingsRes] = useState<MeetingsListResponse | null>(null);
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

    if (viewMode === 'speeches') {
      api
        .getSpeeches(
          {
            session: session ? Number(session) : undefined,
            house: house || undefined,
            meeting_name: meetingName || undefined,
            speaker_group: speakerGroup || undefined,
            speaker: speaker.trim() || undefined,
            date_from: dateFrom || undefined,
            date_to: dateTo || undefined,
            q: debouncedQ || undefined,
            limit,
            offset,
          },
          controller.signal
        )
        .then((res) => setSpeechesRes(res))
        .catch((err) => {
          if (err?.name !== 'AbortError') setError(err?.message || '会議録の取得に失敗しました');
        })
        .finally(() => setLoading(false));
    } else {
      api
        .getMeetings(
          {
            session: session ? Number(session) : undefined,
            house: house || undefined,
            meeting_name: meetingName || undefined,
            date_from: dateFrom || undefined,
            date_to: dateTo || undefined,
            limit,
            offset,
          },
          controller.signal
        )
        .then((res) => setMeetingsRes(res))
        .catch((err) => {
          if (err?.name !== 'AbortError') setError(err?.message || '会議一覧の取得に失敗しました');
        })
        .finally(() => setLoading(false));
    }

    return () => controller.abort();
  }, [viewMode, session, house, meetingName, speakerGroup, speaker, dateFrom, dateTo, debouncedQ, offset]);

  const total = viewMode === 'speeches' ? speechesRes?.total ?? 0 : meetingsRes?.total ?? 0;

  return (
    <div className="flex flex-col h-full min-h-0">
      {/* Header & Mode Switch */}
      <div
        className="p-2.5 border-b space-y-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center justify-between gap-1">
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: 'var(--accent-diet)' }}
          >
            国会会議録 (NDL)
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              onClick={() => {
                setViewMode('speeches');
                setOffset(0);
              }}
              className="px-1.5 py-0.5 rounded text-[10px] font-medium cursor-pointer"
              style={{
                backgroundColor: viewMode === 'speeches' ? 'var(--accent-diet-bg)' : 'transparent',
                color: viewMode === 'speeches' ? 'var(--accent-diet)' : 'var(--text-muted)',
              }}
            >
              発言
            </button>
            <button
              type="button"
              onClick={() => {
                setViewMode('meetings');
                setOffset(0);
              }}
              className="px-1.5 py-0.5 rounded text-[10px] font-medium cursor-pointer"
              style={{
                backgroundColor: viewMode === 'meetings' ? 'var(--accent-diet-bg)' : 'transparent',
                color: viewMode === 'meetings' ? 'var(--accent-diet)' : 'var(--text-muted)',
              }}
            >
              会議単位
            </button>
            <button
              type="button"
              onClick={() => setShowFilters((v) => !v)}
              title="フィルタ開閉"
              className="p-1 rounded hover:bg-white/5 cursor-pointer"
              style={{ color: showFilters ? 'var(--accent-diet)' : 'var(--text-muted)' }}
            >
              <Filter className="w-3 h-3" />
            </button>
          </div>
        </div>

        {/* Keyword input */}
        {viewMode === 'speeches' && (
          <div className="relative">
            <Search
              className="w-3.5 h-3.5 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
              style={{ color: 'var(--text-muted)' }}
            />
            <input
              type="text"
              value={qInput}
              onChange={(e) => setQInput(e.target.value)}
              placeholder="発言本文を PGroonga 検索…"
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
        )}

        {/* Filters */}
        {showFilters && (
          <div className="space-y-1.5 text-[11px]">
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
                {(speechesRes?.facets.sessions || []).map((s) => (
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
                {(speechesRes?.facets.houses?.length
                  ? speechesRes.facets.houses
                  : ['衆議院', '参議院']
                ).map((h) => (
                  <option key={h} value={h}>
                    {h}
                  </option>
                ))}
              </select>
            </div>

            <select
              value={meetingName}
              onChange={(e) => {
                setMeetingName(e.target.value);
                setOffset(0);
              }}
              className="w-full h-6 px-1.5 rounded border text-[11px] outline-none"
              style={{
                backgroundColor: 'var(--bg-input)',
                borderColor: 'var(--border-default)',
                color: 'var(--text-primary)',
              }}
            >
              <option value="">すべての委員会・本会議</option>
              {(speechesRes?.facets.meetings || []).map((m) => (
                <option key={m.meeting_name} value={m.meeting_name}>
                  {m.meeting_name} ({m.count})
                </option>
              ))}
            </select>

            {viewMode === 'speeches' && (
              <>
                <select
                  value={speakerGroup}
                  onChange={(e) => {
                    setSpeakerGroup(e.target.value);
                    setOffset(0);
                  }}
                  className="w-full h-6 px-1.5 rounded border text-[11px] outline-none"
                  style={{
                    backgroundColor: 'var(--bg-input)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-primary)',
                  }}
                >
                  <option value="">すべての会派・政党</option>
                  {(speechesRes?.facets.speaker_groups || []).map((g) => (
                    <option key={g.speaker_group} value={g.speaker_group}>
                      {g.speaker_group || '無所属・政府側'} ({g.count})
                    </option>
                  ))}
                </select>

                <input
                  type="text"
                  value={speaker}
                  onChange={(e) => {
                    setSpeaker(e.target.value);
                    setOffset(0);
                  }}
                  placeholder="発言者名で絞り込み…"
                  className="w-full h-6 px-2 rounded border text-[11px] outline-none"
                  style={{
                    backgroundColor: 'var(--bg-input)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-primary)',
                  }}
                />
              </>
            )}

            <div className="grid grid-cols-2 gap-1.5">
              <input
                type="date"
                value={dateFrom}
                onChange={(e) => {
                  setDateFrom(e.target.value);
                  setOffset(0);
                }}
                title="開始日"
                className="h-6 px-1.5 rounded border text-[10.5px] font-mono-ide outline-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              />
              <input
                type="date"
                value={dateTo}
                onChange={(e) => {
                  setDateTo(e.target.value);
                  setOffset(0);
                }}
                title="終了日"
                className="h-6 px-1.5 rounded border text-[10.5px] font-mono-ide outline-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              />
            </div>
          </div>
        )}

        {/* Total & Pagination */}
        <div className="flex items-center justify-between text-[10.5px] font-mono-ide">
          <span style={{ color: 'var(--text-muted)' }}>
            {formatNumber(total)}件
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

      {/* Results List */}
      <div className="flex-1 overflow-y-auto divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
        {loading && !speechesRes && !meetingsRes ? (
          <div className="py-10 flex flex-col items-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
            <Loader2 className="w-4 h-4 animate-spin" />
            <span>国会会議録を読み込み中…</span>
          </div>
        ) : error ? (
          <div className="p-3 text-xs" style={{ color: 'var(--note-rose)' }}>
            {error}
          </div>
        ) : viewMode === 'speeches' ? (
          !speechesRes || speechesRes.items.length === 0 ? (
            <div className="py-10 text-center text-xs px-3" style={{ color: 'var(--text-muted)' }}>
              条件に一致する国会発言がありません
            </div>
          ) : (
            speechesRes.items.map((item) => {
              const selected = activeSpeechId === item.speech_id;
              return (
                <button
                  key={item.speech_id}
                  type="button"
                  onClick={(e) =>
                    onNavigate(
                      {
                        kind: 'speech',
                        id: item.speech_id,
                        title: `${item.speaker || '発言者'} (${item.meeting_name})`,
                        subtitle: `${item.house} 第${item.session_number}回 · ${item.meeting_date}`,
                      },
                      e.metaKey || e.ctrlKey
                    )
                  }
                  className="w-full text-left px-2.5 py-2 transition-colors hover:bg-white/5 cursor-pointer space-y-1"
                  style={{
                    backgroundColor: selected ? 'var(--accent-diet-bg)' : 'transparent',
                    borderLeft: selected ? '2px solid var(--accent-diet)' : '2px solid transparent',
                  }}
                >
                  <div className="flex items-center justify-between gap-1.5">
                    <span className="text-xs font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                      {item.speaker || '（発言者不明）'}
                    </span>
                    <span className="font-mono-ide text-[10px] shrink-0" style={{ color: 'var(--text-muted)' }}>
                      {formatDateShort(item.meeting_date)}
                    </span>
                  </div>
                  <div className="flex items-center gap-1 flex-wrap text-[10px]">
                    <span
                      className="px-1 py-0.2 rounded"
                      style={{ backgroundColor: 'var(--accent-diet-bg)', color: 'var(--accent-diet)' }}
                    >
                      {item.house} {item.meeting_name}
                    </span>
                    {item.speaker_group && (
                      <span
                        className="px-1 py-0.2 rounded truncate max-w-[130px]"
                        style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-secondary)' }}
                      >
                        {item.speaker_group}
                      </span>
                    )}
                    {item.ref_count > 0 && (
                      <span
                        className="inline-flex items-center gap-0.5 px-1 rounded ml-auto font-mono-ide"
                        style={{ backgroundColor: 'var(--accent-ref-bg)', color: 'var(--accent-ref)' }}
                      >
                        <Link2 className="w-2.5 h-2.5" />
                        {item.ref_count}
                      </span>
                    )}
                  </div>
                  {item.snippet_html && (
                    <div className="text-[11px] line-clamp-2 leading-relaxed" style={{ color: 'var(--text-secondary)' }}>
                      <HighlightSnippet html={item.snippet_html} />
                    </div>
                  )}
                </button>
              );
            })
          )
        ) : !meetingsRes || meetingsRes.items.length === 0 ? (
          <div className="py-10 text-center text-xs px-3" style={{ color: 'var(--text-muted)' }}>
            条件に一致する会議がありません
          </div>
        ) : (
          meetingsRes.items.map((m) => {
            const selected = activeMeetingId === m.issue_id;
            return (
              <button
                key={m.issue_id}
                type="button"
                onClick={(e) =>
                  onNavigate(
                    {
                      kind: 'meeting',
                      id: m.issue_id,
                      title: `${m.house} ${m.meeting_name} ${m.issue_number}`,
                      subtitle: m.meeting_date,
                    },
                    e.metaKey || e.ctrlKey
                  )
                }
                className="w-full text-left px-2.5 py-2 transition-colors hover:bg-white/5 cursor-pointer space-y-1"
                style={{
                  backgroundColor: selected ? 'var(--accent-diet-bg)' : 'transparent',
                  borderLeft: selected ? '2px solid var(--accent-diet)' : '2px solid transparent',
                }}
              >
                <div className="flex items-center justify-between gap-1.5">
                  <span className="flex items-center gap-1.5 min-w-0">
                    <Landmark className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-diet)' }} />
                    <span className="text-xs font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                      {m.house} {m.meeting_name}
                    </span>
                  </span>
                  <span className="font-mono-ide text-[10px] shrink-0" style={{ color: 'var(--text-muted)' }}>
                    {formatDateShort(m.meeting_date)}
                  </span>
                </div>
                <div className="flex items-center justify-between text-[10.5px] font-mono-ide" style={{ color: 'var(--text-muted)' }}>
                  <span>
                    第{m.session_number}回 {m.issue_number}
                  </span>
                  <span className="inline-flex items-center gap-1">
                    <MessageSquareText className="w-3 h-3" />
                    {m.speech_count}発言
                  </span>
                </div>
              </button>
            );
          })
        )}
      </div>
    </div>
  );
}
