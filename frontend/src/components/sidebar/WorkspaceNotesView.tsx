import { useEffect, useState } from 'react';
import { FolderKanban, Loader2, Plus, StickyNote, Trash2 } from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, WorkspaceAnnotation, WorkspaceProject } from '../../types/api';
import { formatDateShort } from '../../utils/format';
import { getNoteColorStyle } from '../../utils/noteColors';

interface WorkspaceNotesViewProps {
  workspaceProjects: WorkspaceProject[];
  activeProjectId: string;
  refreshSignal: number;
  onSelectProject: (id: string) => void;
  onOpenProjectManager: (createNew?: boolean) => void;
  onAnnotationsChanged: () => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function WorkspaceNotesView({
  workspaceProjects,
  activeProjectId,
  refreshSignal,
  onSelectProject,
  onOpenProjectManager,
  onAnnotationsChanged,
  onNavigate,
}: WorkspaceNotesViewProps) {
  const [annotations, setAnnotations] = useState<WorkspaceAnnotation[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    api
      .getAnnotations({ workspace_project_id: activeProjectId }, controller.signal)
      .then((res) => setAnnotations(res.annotations))
      .catch(() => {})
      .finally(() => setLoading(false));
    return () => controller.abort();
  }, [activeProjectId, refreshSignal]);

  const handleDelete = async (id: string, e: React.MouseEvent) => {
    e.stopPropagation();
    try {
      await api.deleteAnnotation(id);
      setAnnotations((prev) => prev.filter((a) => a.id !== id));
      onAnnotationsChanged();
    } catch {
      // ignore
    }
  };

  const handleOpenAnnotation = (ann: WorkspaceAnnotation, toSide: boolean) => {
    const kind =
      ann.target_type === 'speech'
        ? 'speech'
        : ann.target_type === 'recipient'
          ? 'recipient'
          : ann.target_type === 'question'
            ? 'question'
            : ann.target_type === 'meeting'
              ? 'meeting'
              : 'project';
    onNavigate(
      {
        kind,
        id: ann.target_id,
        title: ann.target_title || ann.target_id,
        fiscalYear: ann.fiscal_year,
      },
      toSide
    );
  };

  return (
    <div className="flex flex-col h-full min-h-0">
      <div
        className="p-2.5 border-b space-y-2 shrink-0"
        style={{ borderColor: 'var(--border-subtle)' }}
      >
        <div className="flex items-center justify-between">
          <span
            className="text-[11px] font-semibold uppercase tracking-wider"
            style={{ color: 'var(--note-amber)' }}
          >
            案件管理・リサーチノート
          </span>
          <button
            type="button"
            onClick={() => onOpenProjectManager(true)}
            className="px-1.5 py-0.5 rounded border text-[10px] inline-flex items-center gap-0.5 cursor-pointer"
            style={{
              backgroundColor: 'var(--bg-canvas)',
              borderColor: 'var(--border-default)',
              color: 'var(--accent-primary)',
            }}
          >
            <Plus className="w-3 h-3" />
            新規案件
          </button>
        </div>

        {/* Project selector pills */}
        <div className="space-y-1 max-h-36 overflow-y-auto">
          {workspaceProjects.map((p) => {
            const style = getNoteColorStyle(p.color);
            const active = p.id === activeProjectId;
            return (
              <button
                key={p.id}
                type="button"
                onClick={() => onSelectProject(p.id)}
                className="w-full text-left px-2 py-1.5 rounded-md border flex items-center justify-between gap-2 text-xs cursor-pointer"
                style={{
                  backgroundColor: active ? style.bg : 'var(--bg-canvas)',
                  borderColor: active ? style.border : 'var(--border-subtle)',
                  color: active ? 'var(--text-primary)' : 'var(--text-secondary)',
                }}
              >
                <span className="flex items-center gap-1.5 min-w-0">
                  <span className="w-2 h-2 rounded-full shrink-0" style={{ backgroundColor: style.color }} />
                  <span className="truncate font-medium">{p.name}</span>
                </span>
                <span className="font-mono-ide text-[10px] opacity-75 shrink-0">
                  {p.annotation_count}
                </span>
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={() => onOpenProjectManager(false)}
          className="w-full h-6 rounded border text-[10.5px] flex items-center justify-center gap-1 cursor-pointer hover:bg-white/5"
          style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
        >
          <FolderKanban className="w-3 h-3" />
          案件一覧を管理…
        </button>
      </div>

      {/* Annotations in active project */}
      <div className="flex-1 overflow-y-auto p-2 space-y-2">
        {loading ? (
          <div className="py-8 flex justify-center">
            <Loader2 className="w-4 h-4 animate-spin" style={{ color: 'var(--text-muted)' }} />
          </div>
        ) : annotations.length === 0 ? (
          <div className="py-10 text-center space-y-1.5 px-3 text-xs" style={{ color: 'var(--text-muted)' }}>
            <StickyNote className="w-5 h-5 mx-auto opacity-50" />
            <div>この案件にはまだリサーチノートがありません</div>
            <div className="text-[10.5px]">
              行政事業や国会発言を開いて右インスペクタからメモを追加できます
            </div>
          </div>
        ) : (
          annotations.map((ann) => {
            const cStyle = getNoteColorStyle(ann.color);
            return (
              <div
                key={ann.id}
                onClick={(e) => handleOpenAnnotation(ann, e.metaKey || e.ctrlKey)}
                className="p-2.5 rounded-lg border cursor-pointer hover:bg-white/5 space-y-1.5"
                style={{
                  backgroundColor: 'var(--bg-canvas)',
                  borderColor: 'var(--border-subtle)',
                  borderLeft: `3px solid ${cStyle.color}`,
                }}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="text-[11px] font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                    {ann.target_title || `${ann.target_type} #${ann.target_id}`}
                  </div>
                  <button
                    type="button"
                    onClick={(e) => handleDelete(ann.id, e)}
                    title="メモ削除"
                    className="p-0.5 rounded hover:bg-white/10 shrink-0 cursor-pointer"
                    style={{ color: 'var(--text-muted)' }}
                  >
                    <Trash2 className="w-3 h-3" />
                  </button>
                </div>
                {ann.quote_text && (
                  <div
                    className="text-[10.5px] pl-2 border-l-2 line-clamp-2 italic"
                    style={{ borderColor: cStyle.border, color: 'var(--text-muted)' }}
                  >
                    {ann.quote_text}
                  </div>
                )}
                <div className="text-xs leading-relaxed whitespace-pre-wrap" style={{ color: 'var(--text-secondary)' }}>
                  {ann.memo}
                </div>
                <div className="flex items-center justify-between gap-1 flex-wrap pt-0.5">
                  <div className="flex items-center gap-1 flex-wrap">
                    {ann.tags.map((tag) => (
                      <span
                        key={tag}
                        className="px-1.5 py-0.2 rounded text-[9.5px]"
                        style={{ backgroundColor: cStyle.bg, color: cStyle.color }}
                      >
                        #{tag}
                      </span>
                    ))}
                  </div>
                  <span className="font-mono-ide text-[9.5px]" style={{ color: 'var(--text-muted)' }}>
                    {formatDateShort(ann.updated_at)}
                  </span>
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
