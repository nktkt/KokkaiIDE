import React, { useEffect, useMemo, useState } from 'react';
import {
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  Landmark,
  Loader2,
  MessageSquareText,
  Sparkles,
  StickyNote,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  ExtractedEntity,
  NavTarget,
  SpeechDetailResponse,
} from '../../types/api';
import { formatDateShort } from '../../utils/format';

interface SpeechViewerProps {
  speechId: string;
  onLoadedDetail?: (detail: SpeechDetailResponse) => void;
  onQuickAddNote: (quoteText: string, anchorLine: number) => void;
  onSearchTerm: (q: string) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

interface HoveredEntityState {
  entity: ExtractedEntity;
  x: number;
  y: number;
}

function getEntityClassName(kind: string): string {
  switch (kind) {
    case 'project':
      return 'entity-project';
    case 'recipient':
      return 'entity-recipient';
    case 'amount':
      return 'entity-amount';
    case 'law':
    case 'statute':
      return 'entity-law';
    case 'answer':
    case 'past_answer':
      return 'entity-answer';
    default:
      return 'entity-project';
  }
}

function getEntityKindLabel(kind: string): string {
  switch (kind) {
    case 'project':
      return '行政事業';
    case 'recipient':
      return '支出先法人';
    case 'amount':
      return '金額';
    case 'law':
    case 'statute':
      return '根拠法令';
    case 'answer':
    case 'past_answer':
      return '過去答弁';
    default:
      return kind;
  }
}

export function SpeechViewer({
  speechId,
  onLoadedDetail,
  onQuickAddNote,
  onSearchTerm,
  onNavigate,
}: SpeechViewerProps) {
  const [detail, setDetail] = useState<SpeechDetailResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [showHighlights, setShowHighlights] = useState(true);
  const [hovered, setHovered] = useState<HoveredEntityState | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    setHovered(null);
    api
      .getSpeechDetail(speechId, controller.signal)
      .then((res) => {
        setDetail(res);
        onLoadedDetail?.(res);
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') {
          setError(err?.message || '発言データの取得に失敗しました');
        }
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [speechId]);

  const handleEntityClick = (entity: ExtractedEntity, e: React.MouseEvent) => {
    const toSide = e.metaKey || e.ctrlKey;
    if (entity.target_type === 'project' && entity.target_id) {
      onNavigate(
        {
          kind: 'project',
          id: entity.target_id,
          title: entity.preview_title || entity.matched_text,
          fiscalYear: entity.fiscal_year,
        },
        toSide
      );
      return;
    }
    if (entity.target_type === 'recipient' && entity.target_id) {
      onNavigate(
        {
          kind: 'recipient',
          id: entity.target_id,
          title: entity.preview_title || entity.matched_text,
          fiscalYear: entity.fiscal_year,
        },
        toSide
      );
      return;
    }
    if (entity.target_type === 'question' && entity.target_id) {
      onNavigate(
        {
          kind: 'question',
          id: entity.target_id,
          title: entity.preview_title || entity.matched_text,
        },
        toSide
      );
      return;
    }
    if (entity.target_type === 'speech' && entity.target_id) {
      onNavigate(
        {
          kind: 'speech',
          id: entity.target_id,
          title: entity.preview_title || entity.matched_text,
        },
        toSide
      );
      return;
    }
    if (
      entity.kind === 'law' ||
      entity.kind === 'statute' ||
      entity.target_type === 'statute' ||
      entity.kind === 'answer' ||
      entity.kind === 'past_answer'
    ) {
      onSearchTerm(entity.matched_text);
    }
  };

  // Build non-overlapping annotated segments using Unicode scalar indices (Array.from)
  const annotatedSegments = useMemo(() => {
    if (!detail) return [];
    const text = detail.speech.speech_text || '';
    if (!showHighlights || !detail.entities || detail.entities.length === 0) {
      return [{ text, entity: null as ExtractedEntity | null }];
    }

    const chars = Array.from(text);
    const totalLen = chars.length;

    const sorted = [...detail.entities]
      .filter((ent) => ent.start_char >= 0 && ent.end_char > ent.start_char && ent.start_char < totalLen)
      .sort((a, b) => a.start_char - b.start_char || b.confidence - a.confidence);

    const segments: Array<{ text: string; entity: ExtractedEntity | null }> = [];
    let cursor = 0;

    for (const ent of sorted) {
      if (ent.start_char < cursor) continue; // skip overlapping
      const end = Math.min(totalLen, ent.end_char);
      if (ent.start_char > cursor) {
        segments.push({ text: chars.slice(cursor, ent.start_char).join(''), entity: null });
      }
      segments.push({ text: chars.slice(ent.start_char, end).join(''), entity: ent });
      cursor = end;
    }

    if (cursor < totalLen) {
      segments.push({ text: chars.slice(cursor).join(''), entity: null });
    }
    return segments;
  }, [detail, showHighlights]);

  if (loading && !detail) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>国会会議録を読み込み中…</span>
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-2">
        <div className="text-sm font-semibold" style={{ color: 'var(--note-rose)' }}>
          会議録を読み込めませんでした
        </div>
        <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
          {error || speechId}
        </div>
      </div>
    );
  }

  const sp = detail.speech;

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full overflow-hidden relative">
      {/* Header */}
      <div
        className="px-4 py-3 border-b space-y-2 shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 flex-wrap text-[11px]">
            <span
              className="px-2 py-0.5 rounded font-semibold"
              style={{ backgroundColor: 'var(--accent-diet-bg)', color: 'var(--accent-diet)' }}
            >
              {sp.house} 第{sp.session_number}回国会
            </span>
            <span className="font-semibold" style={{ color: 'var(--text-primary)' }}>
              {sp.meeting_name}
            </span>
            <span className="font-mono-ide" style={{ color: 'var(--text-muted)' }}>
              {formatDateShort(sp.meeting_date)} · 発言 #{sp.speech_order}
            </span>
          </div>

          <div className="flex items-center gap-1.5">
            {detail.prev_speech_id && (
              <button
                type="button"
                onClick={() =>
                  onNavigate({ kind: 'speech', id: detail.prev_speech_id!, title: '前の発言' }, false)
                }
                className="h-6 px-2 rounded border text-[11px] inline-flex items-center gap-0.5 cursor-pointer hover:bg-white/5"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ChevronLeft className="w-3.5 h-3.5" />
                前の発言
              </button>
            )}
            {detail.next_speech_id && (
              <button
                type="button"
                onClick={() =>
                  onNavigate({ kind: 'speech', id: detail.next_speech_id!, title: '次の発言' }, false)
                }
                className="h-6 px-2 rounded border text-[11px] inline-flex items-center gap-0.5 cursor-pointer hover:bg-white/5"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                次の発言
                <ChevronRight className="w-3.5 h-3.5" />
              </button>
            )}
            <button
              type="button"
              onClick={(e) =>
                onNavigate(
                  {
                    kind: 'meeting',
                    id: sp.issue_id,
                    title: `${sp.house} ${sp.meeting_name} (${sp.meeting_date})`,
                  },
                  e.metaKey || e.ctrlKey
                )
              }
              className="h-6 px-2 rounded border text-[11px] inline-flex items-center gap-1 cursor-pointer hover:bg-white/5"
              style={{ borderColor: 'var(--border-default)', color: 'var(--accent-diet)' }}
            >
              <MessageSquareText className="w-3 h-3" />
              会議全体
            </button>
          </div>
        </div>

        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-2 flex-wrap">
            <Landmark className="w-4 h-4 shrink-0" style={{ color: 'var(--accent-diet)' }} />
            <h1 className="text-base font-bold" style={{ color: 'var(--text-primary)' }}>
              {sp.speaker || '（発言者不明）'}
            </h1>
            {sp.speaker_position && (
              <span
                className="px-2 py-0.5 rounded text-[11px] font-medium border"
                style={{
                  backgroundColor: 'var(--bg-canvas)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-secondary)',
                }}
              >
                {sp.speaker_position}
              </span>
            )}
            {sp.speaker_group && (
              <span
                className="px-2 py-0.5 rounded text-[11px]"
                style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-secondary)' }}
              >
                {sp.speaker_group}
              </span>
            )}
          </div>

          <div className="flex items-center gap-1.5 text-[11px]">
            <button
              type="button"
              onClick={() => setShowHighlights((v) => !v)}
              className="h-6 px-2 rounded border inline-flex items-center gap-1 cursor-pointer"
              style={{
                backgroundColor: showHighlights ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
                borderColor: showHighlights ? 'var(--accent-ref-border)' : 'var(--border-default)',
                color: showHighlights ? 'var(--accent-primary)' : 'var(--text-muted)',
              }}
            >
              <Sparkles className="w-3 h-3" />
              <span>抽出リンク ({detail.entities.length})</span>
            </button>

            <button
              type="button"
              onClick={() => onQuickAddNote((sp.speech_text || '').slice(0, 140), sp.speech_order || 1)}
              className="h-6 px-2 rounded border inline-flex items-center gap-1 cursor-pointer hover:bg-white/5"
              style={{ borderColor: 'var(--border-default)', color: 'var(--note-amber)' }}
            >
              <StickyNote className="w-3 h-3" />
              メモ
            </button>

            {sp.speech_url && (
              <a
                href={sp.speech_url}
                target="_blank"
                rel="noopener noreferrer"
                className="h-6 px-2 rounded border inline-flex items-center gap-1 hover:opacity-80"
                style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
              >
                <ExternalLink className="w-3 h-3" />
                NDL
              </a>
            )}
          </div>
        </div>

        {/* Entity Color Legend */}
        {showHighlights && detail.entities.length > 0 && (
          <div className="flex items-center gap-2.5 flex-wrap text-[10.5px] pt-0.5" style={{ color: 'var(--text-muted)' }}>
            <span>クリックでジャンプ / ⌘+Click で分割表示:</span>
            <span className="entity-project text-[10px]">行政事業</span>
            <span className="entity-recipient text-[10px]">支出先法人</span>
            <span className="entity-amount text-[10px]">金額</span>
            <span className="entity-law text-[10px]">根拠法令</span>
            <span className="entity-answer text-[10px]">過去答弁</span>
          </div>
        )}
      </div>

      {/* Transcript Body */}
      <div className="flex-1 overflow-y-auto px-6 py-5">
        <div
          className="max-w-[82ch] mx-auto text-[14.5px] kokkai-prose whitespace-pre-wrap"
          style={{ color: 'var(--text-primary)' }}
        >
          {annotatedSegments.map((seg, idx) => {
            if (!seg.entity) {
              return <React.Fragment key={idx}>{seg.text}</React.Fragment>;
            }
            const ent = seg.entity;
            return (
              <span
                key={idx}
                className={getEntityClassName(ent.kind)}
                onClick={(e) => handleEntityClick(ent, e)}
                onMouseEnter={(e) => {
                  const rect = e.currentTarget.getBoundingClientRect();
                  setHovered({
                    entity: ent,
                    x: Math.min(window.innerWidth - 320, Math.max(12, rect.left)),
                    y: rect.bottom + 8,
                  });
                }}
                onMouseLeave={() => setHovered(null)}
              >
                {seg.text}
              </span>
            );
          })}
        </div>
      </div>

      {/* Hover Preview Popover */}
      {hovered && (
        <div
          className="fixed z-50 w-76 rounded-xl border p-3 space-y-1.5 pointer-events-none"
          style={{
            left: `${hovered.x}px`,
            top: `${Math.min(window.innerHeight - 140, hovered.y)}px`,
            backgroundColor: 'var(--bg-elevated)',
            borderColor: 'var(--border-default)',
            boxShadow: 'var(--shadow-popover)',
          }}
        >
          <div className="flex items-center justify-between gap-2 text-[10px] font-mono-ide">
            <span className="font-semibold" style={{ color: 'var(--accent-primary)' }}>
              {getEntityKindLabel(hovered.entity.kind)}
            </span>
            <span style={{ color: 'var(--text-muted)' }}>
              信頼度 {Math.round(hovered.entity.confidence * 100)}%
            </span>
          </div>
          <div className="text-xs font-bold leading-snug" style={{ color: 'var(--text-primary)' }}>
            {hovered.entity.preview_title || hovered.entity.matched_text}
          </div>
          {hovered.entity.preview_summary && (
            <div className="text-[11px] font-mono-ide" style={{ color: 'var(--text-secondary)' }}>
              {hovered.entity.preview_summary}
            </div>
          )}
          {hovered.entity.target_id && (
            <div className="text-[10px] pt-0.5" style={{ color: 'var(--accent-ref)' }}>
              クリックで開く · ⌘+Click で分割表示
            </div>
          )}
        </div>
      )}
    </div>
  );
}
