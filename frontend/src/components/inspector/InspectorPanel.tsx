import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  Building2,
  FolderTree,
  Landmark,
  Link2,
  Loader2,
  Plus,
  Scale,
  StickyNote,
  Trash2,
  X,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  EditorTab,
  NavTarget,
  ProjectDetailResponse,
  QuestionDetailResponse,
  RecipientDetailResponse,
  SpeechDetailResponse,
  WorkspaceAnnotation,
} from '../../types/api';
import { formatDateShort, formatYen } from '../../utils/format';
import { getNoteColorStyle, NOTE_COLORS, type NoteColor } from '../../utils/noteColors';

export interface PendingNoteDraft {
  nonce: number;
  targetType: string;
  targetId: string;
  targetTitle: string;
  fiscalYear: number | null;
  quoteText: string;
  anchorLine: number;
}

interface InspectorPanelProps {
  open: boolean;
  width: number;
  activeTab: EditorTab | null;
  activeWorkspaceProjectId: string;
  activeWorkspaceProjectName: string;
  projectDetail: ProjectDetailResponse | null;
  speechDetail: SpeechDetailResponse | null;
  recipientDetail: RecipientDetailResponse | null;
  questionDetail: QuestionDetailResponse | null;
  pendingNoteDraft: PendingNoteDraft | null;
  annotationsRefreshSignal: number;
  onAnnotationsChanged: () => void;
  onSearchTerm: (q: string) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
  onClose: () => void;
}

export function InspectorPanel({
  open,
  width,
  activeTab,
  activeWorkspaceProjectId,
  activeWorkspaceProjectName,
  projectDetail,
  speechDetail,
  recipientDetail,
  questionDetail,
  pendingNoteDraft,
  annotationsRefreshSignal,
  onAnnotationsChanged,
  onSearchTerm,
  onNavigate,
  onClose,
}: InspectorPanelProps) {
  const [tab, setTab] = useState<'refs' | 'notes'>('refs');
  const [annotations, setAnnotations] = useState<WorkspaceAnnotation[]>([]);
  const [notesLoading, setNotesLoading] = useState(false);

  // Quick note form state
  const [memo, setMemo] = useState('');
  const [quoteText, setQuoteText] = useState('');
  const [anchorLine, setAnchorLine] = useState(1);
  const [color, setColor] = useState<NoteColor>('amber');
  const [tagsText, setTagsText] = useState('');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (pendingNoteDraft) {
      setTab('notes');
      setQuoteText(pendingNoteDraft.quoteText);
      setAnchorLine(pendingNoteDraft.anchorLine);
    }
  }, [pendingNoteDraft]);

  const targetType = activeTab?.kind || null;
  const targetId = activeTab?.id || null;

  useEffect(() => {
    if (!open || !targetType || !targetId) {
      setAnnotations([]);
      return;
    }
    const controller = new AbortController();
    setNotesLoading(true);
    api
      .getAnnotations(
        {
          workspace_project_id: activeWorkspaceProjectId,
          target_type: targetType,
          target_id: targetId,
        },
        controller.signal
      )
      .then((res) => setAnnotations(res.annotations))
      .catch(() => {})
      .finally(() => setNotesLoading(false));
    return () => controller.abort();
  }, [open, activeWorkspaceProjectId, targetType, targetId, annotationsRefreshSignal]);

  if (!open) return null;

  const handleSaveNote = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeTab || !memo.trim()) return;
    setSaving(true);
    try {
      const tags = tagsText
        .split(/[,、\s]+/)
        .map((s) => s.trim())
        .filter(Boolean);
      const res = await api.createAnnotation({
        workspace_project_id: activeWorkspaceProjectId,
        target_type: activeTab.kind,
        target_id: activeTab.id,
        fiscal_year: activeTab.fiscalYear ?? null,
        target_title: activeTab.title,
        anchor_line: anchorLine,
        quote_text: quoteText.trim(),
        memo: memo.trim(),
        color,
        tags,
      });
      setAnnotations((prev) => [res.annotation, ...prev]);
      setMemo('');
      setQuoteText('');
      setTagsText('');
      onAnnotationsChanged();
    } catch {
      // ignore
    } finally {
      setSaving(false);
    }
  };

  const handleDeleteNote = async (id: string) => {
    try {
      await api.deleteAnnotation(id);
      setAnnotations((prev) => prev.filter((a) => a.id !== id));
      onAnnotationsChanged();
    } catch {
      // ignore
    }
  };

  const renderContextualRefs = () => {
    if (!activeTab) {
      return (
        <div className="py-10 px-4 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
          行政事業・国会発言・支出先法人を開くと、ここに双方向クロスリファレンスが表示されます
        </div>
      );
    }

    if (activeTab.kind === 'project') {
      const detail = projectDetail?.project.project_id === activeTab.id ? projectDetail : null;
      if (!detail) {
        return (
          <div className="py-10 flex justify-center">
            <Loader2 className="w-4 h-4 animate-spin" style={{ color: 'var(--text-muted)' }} />
          </div>
        );
      }

      return (
        <div className="p-3 space-y-4">
          {/* Diet Speeches Mentioning This Project */}
          <div className="space-y-2">
            <div className="flex items-center justify-between text-[11px] font-semibold" style={{ color: 'var(--accent-diet)' }}>
              <span className="inline-flex items-center gap-1">
                <Landmark className="w-3.5 h-3.5" />
                この事業に言及した国会発言
              </span>
              <span className="font-mono-ide">{detail.related_speeches.length}</span>
            </div>
            {detail.related_speeches.length === 0 ? (
              <div className="text-[11px] p-2.5 rounded-lg border" style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)', color: 'var(--text-muted)' }}>
                一致する国会言及は未検出です
              </div>
            ) : (
              <div className="space-y-1.5">
                {detail.related_speeches.map((sp) => (
                  <button
                    key={sp.speech_id}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'speech',
                          id: sp.speech_id,
                          title: `${sp.speaker} (${sp.meeting_name})`,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-1"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="flex items-center justify-between gap-1 text-[11px]">
                      <span className="font-semibold truncate">{sp.speaker}</span>
                      <span className="font-mono-ide text-[10px] shrink-0" style={{ color: 'var(--text-muted)' }}>
                        {formatDateShort(sp.meeting_date)}
                      </span>
                    </div>
                    <div className="text-[10px]" style={{ color: 'var(--accent-diet)' }}>
                      {sp.house} {sp.meeting_name}
                    </div>
                    {sp.snippet && (
                      <div className="text-[11px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                        {sp.snippet}
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Related Laws */}
          {detail.project.related_laws.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-[11px] font-semibold inline-flex items-center gap-1" style={{ color: 'var(--text-secondary)' }}>
                <Scale className="w-3.5 h-3.5" />
                根拠法令 ({detail.project.related_laws.length})
              </div>
              <div className="flex flex-wrap gap-1.5">
                {detail.project.related_laws.map((law) => (
                  <button
                    key={law}
                    type="button"
                    onClick={() => onSearchTerm(law)}
                    className="px-2 py-1 rounded border text-[11px] cursor-pointer hover:bg-white/5 text-left"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)', color: 'var(--accent-diet)' }}
                  >
                    {law}
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Diagnostics */}
          {detail.diagnostics.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-[11px] font-semibold inline-flex items-center gap-1" style={{ color: 'var(--note-amber)' }}>
                <AlertTriangle className="w-3.5 h-3.5" />
                健全性 Linter ({detail.diagnostics.length})
              </div>
              {detail.diagnostics.map((d) => (
                <div
                  key={d.id}
                  className="p-2 rounded-lg border text-[11px] space-y-0.5"
                  style={{ backgroundColor: 'var(--note-amber-bg)', borderColor: 'var(--note-amber-border)' }}
                >
                  <div className="font-mono-ide text-[10px] font-bold" style={{ color: 'var(--note-amber)' }}>
                    {d.rule_code}
                  </div>
                  <div className="font-semibold">{d.title}</div>
                  {d.detail && <div className="text-[10.5px]" style={{ color: 'var(--text-secondary)' }}>{d.detail}</div>}
                </div>
              ))}
            </div>
          )}
        </div>
      );
    }

    if (activeTab.kind === 'speech') {
      const detail = speechDetail?.speech.speech_id === activeTab.id ? speechDetail : null;
      if (!detail) {
        return (
          <div className="py-10 flex justify-center">
            <Loader2 className="w-4 h-4 animate-spin" style={{ color: 'var(--text-muted)' }} />
          </div>
        );
      }

      const mergedRefsMap = new Map<
        string,
        { target_type: string; target_id: string; fiscal_year: number | null; label: string; summary?: string }
      >();
      for (const ref of detail.references) {
        mergedRefsMap.set(`${ref.target_type}:${ref.target_id}`, {
          target_type: ref.target_type,
          target_id: ref.target_id,
          fiscal_year: ref.fiscal_year,
          label: ref.ref_label,
          summary: ref.snippet,
        });
      }
      for (const e of detail.entities) {
        if (e.target_id && (e.target_type === 'project' || e.target_type === 'recipient')) {
          const key = `${e.target_type}:${e.target_id}`;
          if (!mergedRefsMap.has(key)) {
            mergedRefsMap.set(key, {
              target_type: e.target_type,
              target_id: e.target_id,
              fiscal_year: e.fiscal_year,
              label: e.preview_title || e.matched_text,
              summary: e.preview_summary,
            });
          }
        }
      }
      const mergedRefs = Array.from(mergedRefsMap.values());
      const amounts = detail.entities.filter((e) => e.kind === 'amount');
      const laws = detail.entities.filter((e) => e.kind === 'law' || e.kind === 'statute');

      return (
        <div className="p-3 space-y-4">
          <div className="space-y-2">
            <div className="text-[11px] font-semibold inline-flex items-center gap-1" style={{ color: 'var(--accent-primary)' }}>
              <FolderTree className="w-3.5 h-3.5" />
              発言内の参照事業・法人 ({mergedRefs.length})
            </div>
            {mergedRefs.length === 0 ? (
              <div className="text-[11px] p-2.5 rounded-lg border" style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)', color: 'var(--text-muted)' }}>
                自動リンクされた行政事業・法人はありません
              </div>
            ) : (
              <div className="space-y-1.5">
                {mergedRefs.map((ref) => (
                  <button
                    key={`${ref.target_type}:${ref.target_id}`}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: ref.target_type === 'recipient' ? 'recipient' : 'project',
                          id: ref.target_id,
                          title: ref.label,
                          fiscalYear: ref.fiscal_year,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer space-y-0.5"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="text-xs font-semibold" style={{ color: ref.target_type === 'recipient' ? 'var(--accent-recipient)' : 'var(--accent-primary)' }}>
                      {ref.label}
                    </div>
                    <div className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                      {ref.target_type} · #{ref.target_id}
                      {ref.fiscal_year ? ` · FY${ref.fiscal_year}` : ''}
                    </div>
                    {ref.summary && (
                      <div className="text-[10.5px] line-clamp-1" style={{ color: 'var(--text-secondary)' }}>
                        {ref.summary}
                      </div>
                    )}
                  </button>
                ))}
              </div>
            )}
          </div>

          {amounts.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-[11px] font-semibold" style={{ color: 'var(--accent-budget)' }}>
                言及金額 ({amounts.length})
              </div>
              <div className="flex flex-wrap gap-1.5">
                {amounts.map((a, i) => (
                  <span
                    key={i}
                    className="px-2 py-0.5 rounded font-mono-ide text-[11px] border"
                    style={{
                      backgroundColor: 'var(--accent-budget-bg)',
                      borderColor: 'var(--accent-budget-border)',
                      color: 'var(--accent-budget)',
                    }}
                  >
                    {a.matched_text}
                  </span>
                ))}
              </div>
            </div>
          )}

          {laws.length > 0 && (
            <div className="space-y-1.5">
              <div className="text-[11px] font-semibold" style={{ color: 'var(--accent-diet)' }}>
                言及法令 ({laws.length})
              </div>
              <div className="flex flex-wrap gap-1.5">
                {laws.map((l, i) => (
                  <button
                    key={i}
                    type="button"
                    onClick={() => onSearchTerm(l.matched_text)}
                    className="px-2 py-0.5 rounded text-[11px] border cursor-pointer"
                    style={{
                      backgroundColor: 'var(--accent-diet-bg)',
                      borderColor: 'var(--accent-diet-border)',
                      color: 'var(--accent-diet)',
                    }}
                  >
                    {l.matched_text}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>
      );
    }

    if (activeTab.kind === 'recipient') {
      const detail = recipientDetail?.corporate_number === activeTab.id ? recipientDetail : null;
      if (!detail) {
        return (
          <div className="py-10 flex justify-center">
            <Loader2 className="w-4 h-4 animate-spin" style={{ color: 'var(--text-muted)' }} />
          </div>
        );
      }

      return (
        <div className="p-3 space-y-4">
          <div className="space-y-2">
            <div className="text-[11px] font-semibold inline-flex items-center gap-1" style={{ color: 'var(--accent-recipient)' }}>
              <Building2 className="w-3.5 h-3.5" />
              年度別 受注推移
            </div>
            <div className="space-y-1.5">
              {detail.by_fiscal_year.map((y) => (
                <div
                  key={y.fiscal_year}
                  className="p-2 rounded border flex items-center justify-between text-xs font-mono-ide"
                  style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                >
                  <span>FY{y.fiscal_year} ({y.project_count}事業)</span>
                  <strong style={{ color: 'var(--accent-budget)' }}>{formatYen(y.total_amount)}</strong>
                </div>
              ))}
            </div>
          </div>

          <div className="space-y-2">
            <div className="text-[11px] font-semibold inline-flex items-center gap-1" style={{ color: 'var(--accent-diet)' }}>
              <Landmark className="w-3.5 h-3.5" />
              国会での言及 ({detail.related_speeches.length})
            </div>
            {detail.related_speeches.length === 0 ? (
              <div className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
                国会会議録での直接言及なし
              </div>
            ) : (
              detail.related_speeches.map((sp) => (
                <button
                  key={sp.speech_id}
                  type="button"
                  onClick={(e) =>
                    onNavigate(
                      { kind: 'speech', id: sp.speech_id, title: `${sp.speaker} (${sp.meeting_name})` },
                      e.metaKey || e.ctrlKey
                    )
                  }
                  className="w-full text-left p-2 rounded border hover:bg-white/5 cursor-pointer text-xs space-y-0.5"
                  style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                >
                  <div className="font-semibold">{sp.speaker} · {sp.meeting_name}</div>
                  <div className="text-[10.5px] line-clamp-2" style={{ color: 'var(--text-muted)' }}>{sp.snippet}</div>
                </button>
              ))
            )}
          </div>
        </div>
      );
    }

    if (activeTab.kind === 'question') {
      const detail = questionDetail?.question.question_id === activeTab.id ? questionDetail : null;
      return (
        <div className="p-3 space-y-3">
          <div className="text-[11px] font-semibold" style={{ color: 'var(--accent-primary)' }}>
            関連行政事業 ({detail?.related_projects.length ?? 0})
          </div>
          {(detail?.related_projects || []).map((rp, i) => (
            <button
              key={i}
              type="button"
              onClick={(e) =>
                onNavigate(
                  { kind: 'project', id: rp.target_id, title: rp.ref_label, fiscalYear: rp.fiscal_year },
                  e.metaKey || e.ctrlKey
                )
              }
              className="w-full text-left p-2 rounded border hover:bg-white/5 cursor-pointer text-xs"
              style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
            >
              {rp.ref_label}
            </button>
          ))}
        </div>
      );
    }

    return (
      <div className="p-4 text-xs" style={{ color: 'var(--text-muted)' }}>
        財務省予算書ビューを表示中です。左のサイドバーから個別の RS 事業や国会発言を開くと逆参照を確認できます。
      </div>
    );
  };

  return (
    <aside
      style={{
        width: `${width}px`,
        backgroundColor: 'var(--bg-surface)',
        borderColor: 'var(--border-default)',
      }}
      className="shrink-0 h-full border-l flex flex-col min-h-0 overflow-hidden"
    >
      {/* Top Tabs */}
      <div
        className="h-9 px-2 border-b flex items-center justify-between gap-1 shrink-0"
        style={{ borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() => setTab('refs')}
            className="h-7 px-2 rounded text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer"
            style={{
              backgroundColor: tab === 'refs' ? 'var(--bg-hover)' : 'transparent',
              color: tab === 'refs' ? 'var(--text-primary)' : 'var(--text-muted)',
            }}
          >
            <Link2 className="w-3.5 h-3.5" />
            <span>逆参照・関連</span>
          </button>
          <button
            type="button"
            onClick={() => setTab('notes')}
            className="h-7 px-2 rounded text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer"
            style={{
              backgroundColor: tab === 'notes' ? 'var(--bg-hover)' : 'transparent',
              color: tab === 'notes' ? 'var(--note-amber)' : 'var(--text-muted)',
            }}
          >
            <StickyNote className="w-3.5 h-3.5" />
            <span>ノート ({annotations.length})</span>
          </button>
        </div>

        <button
          type="button"
          onClick={onClose}
          title="右インスペクタを閉じる"
          className="p-1 rounded hover:bg-white/10 cursor-pointer"
          style={{ color: 'var(--text-muted)' }}
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto">
        {tab === 'refs' ? (
          renderContextualRefs()
        ) : (
          <div className="p-3 space-y-3">
            <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
              案件: <strong style={{ color: 'var(--text-primary)' }}>{activeWorkspaceProjectName}</strong>
            </div>

            {activeTab ? (
              <form
                onSubmit={handleSaveNote}
                className="p-2.5 rounded-lg border space-y-2"
                style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-default)' }}
              >
                <div className="text-[11px] font-semibold truncate">
                  メモ対象: {activeTab.title}
                </div>
                {quoteText && (
                  <div
                    className="text-[10.5px] p-1.5 rounded border-l-2 flex items-start justify-between gap-1"
                    style={{
                      backgroundColor: 'var(--bg-surface)',
                      borderColor: 'var(--note-amber)',
                      color: 'var(--text-muted)',
                    }}
                  >
                    <span className="line-clamp-2">{quoteText}</span>
                    <button
                      type="button"
                      onClick={() => setQuoteText('')}
                      className="cursor-pointer shrink-0"
                    >
                      <X className="w-3 h-3" />
                    </button>
                  </div>
                )}
                <textarea
                  rows={3}
                  required
                  value={memo}
                  onChange={(e) => setMemo(e.target.value)}
                  placeholder="論点・検証メモを入力…"
                  className="w-full p-2 rounded border text-xs outline-none resize-y"
                  style={{
                    backgroundColor: 'var(--bg-input)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-primary)',
                  }}
                />
                <input
                  type="text"
                  value={tagsText}
                  onChange={(e) => setTagsText(e.target.value)}
                  placeholder="タグ（カンマ区切り 例: 再委託, 予算委）"
                  className="w-full h-7 px-2 rounded border text-[11px] outline-none"
                  style={{
                    backgroundColor: 'var(--bg-input)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-primary)',
                  }}
                />
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-1.5">
                    {NOTE_COLORS.map((c) => (
                      <button
                        key={c.id}
                        type="button"
                        onClick={() => setColor(c.id)}
                        className="w-4 h-4 rounded-full cursor-pointer"
                        style={{
                          backgroundColor: c.color,
                          outline: color === c.id ? '2px solid var(--text-primary)' : 'none',
                          outlineOffset: '1.5px',
                        }}
                      />
                    ))}
                  </div>
                  <button
                    type="submit"
                    disabled={saving || !memo.trim()}
                    className="h-6 px-2.5 rounded text-[11px] font-semibold inline-flex items-center gap-1 cursor-pointer disabled:opacity-40"
                    style={{ backgroundColor: 'var(--accent-primary)', color: '#0d1117' }}
                  >
                    <Plus className="w-3 h-3" />
                    保存
                  </button>
                </div>
              </form>
            ) : (
              <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
                タブを開くとその事業・発言にメモを追加できます
              </div>
            )}

            {notesLoading ? (
              <div className="py-4 flex justify-center">
                <Loader2 className="w-4 h-4 animate-spin" style={{ color: 'var(--text-muted)' }} />
              </div>
            ) : (
              <div className="space-y-2">
                {annotations.map((ann) => {
                  const st = getNoteColorStyle(ann.color);
                  return (
                    <div
                      key={ann.id}
                      className="p-2.5 rounded-lg border space-y-1.5"
                      style={{
                        backgroundColor: 'var(--bg-canvas)',
                        borderColor: 'var(--border-subtle)',
                        borderLeft: `3px solid ${st.color}`,
                      }}
                    >
                      <div className="flex items-start justify-between gap-2">
                        <div className="text-xs whitespace-pre-wrap leading-relaxed" style={{ color: 'var(--text-primary)' }}>
                          {ann.memo}
                        </div>
                        <button
                          type="button"
                          onClick={() => handleDeleteNote(ann.id)}
                          className="p-0.5 rounded hover:bg-white/10 shrink-0 cursor-pointer"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          <Trash2 className="w-3 h-3" />
                        </button>
                      </div>
                      {ann.quote_text && (
                        <div className="text-[10.5px] italic line-clamp-2" style={{ color: 'var(--text-muted)' }}>
                          「{ann.quote_text}」
                        </div>
                      )}
                      {ann.tags.length > 0 && (
                        <div className="flex flex-wrap gap-1">
                          {ann.tags.map((t) => (
                            <span
                              key={t}
                              className="px-1.5 py-0.2 rounded text-[9.5px]"
                              style={{ backgroundColor: st.bg, color: st.color }}
                            >
                              #{t}
                            </span>
                          ))}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}
      </div>
    </aside>
  );
}
