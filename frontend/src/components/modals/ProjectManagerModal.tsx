import { useEffect, useState } from 'react';
import { Archive, Check, FolderKanban, Pin, Plus, Trash2, X } from 'lucide-react';
import { api } from '../../api/client';
import type { WorkspaceProject } from '../../types/api';
import { getNoteColorStyle, NOTE_COLORS, type NoteColor } from '../../utils/noteColors';

interface ProjectManagerModalProps {
  open: boolean;
  initialCreateMode?: boolean;
  projects: WorkspaceProject[];
  activeProjectId: string;
  onSelectProject: (id: string) => void;
  onProjectsChanged: () => void;
  onClose: () => void;
}

export function ProjectManagerModal({
  open,
  initialCreateMode = false,
  projects,
  activeProjectId,
  onSelectProject,
  onProjectsChanged,
  onClose,
}: ProjectManagerModalProps) {
  const [creating, setCreating] = useState(initialCreateMode);
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [color, setColor] = useState<NoteColor>('sky');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (open) {
      setCreating(initialCreateMode);
      setName('');
      setDescription('');
      setColor('sky');
      setError(null);
    }
  }, [open, initialCreateMode]);

  if (!open) return null;

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const res = await api.createWorkspaceProject({
        name: name.trim(),
        description: description.trim(),
        color,
      });
      onSelectProject(res.project.id);
      onProjectsChanged();
      setCreating(false);
      setName('');
      setDescription('');
    } catch (err) {
      setError(err instanceof Error ? err.message : '案件の作成に失敗しました');
    } finally {
      setBusy(false);
    }
  };

  const handleTogglePin = async (p: WorkspaceProject) => {
    setBusy(true);
    try {
      await api.updateWorkspaceProject(p.id, { pinned: !p.pinned });
      onProjectsChanged();
    } catch {
      // ignore
    } finally {
      setBusy(false);
    }
  };

  const handleToggleArchive = async (p: WorkspaceProject) => {
    setBusy(true);
    try {
      await api.updateWorkspaceProject(p.id, { archived: !p.archived });
      onProjectsChanged();
    } catch {
      // ignore
    } finally {
      setBusy(false);
    }
  };

  const handleDelete = async (p: WorkspaceProject) => {
    if (p.id === 'default') return;
    setBusy(true);
    try {
      await api.deleteWorkspaceProject(p.id);
      if (activeProjectId === p.id) onSelectProject('default');
      onProjectsChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : '削除に失敗しました');
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      style={{ backgroundColor: 'rgba(1, 4, 9, 0.62)', backdropFilter: 'blur(2px)' }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="w-full max-w-xl rounded-xl border overflow-hidden flex flex-col max-h-[82vh]"
        style={{
          backgroundColor: 'var(--bg-surface)',
          borderColor: 'var(--border-default)',
          boxShadow: 'var(--shadow-modal)',
        }}
      >
        <div
          className="px-4 py-3 border-b flex items-center justify-between"
          style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-default)' }}
        >
          <div className="flex items-center gap-2">
            <FolderKanban className="w-4 h-4" style={{ color: 'var(--accent-primary)' }} />
            <h2 className="text-sm font-bold">調査案件（ワークスペース）管理</h2>
          </div>
          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setCreating((v) => !v)}
              className="h-7 px-2.5 rounded-md border text-xs font-medium inline-flex items-center gap-1 cursor-pointer"
              style={{
                backgroundColor: 'var(--accent-ref-bg)',
                borderColor: 'var(--accent-ref-border)',
                color: 'var(--accent-primary)',
              }}
            >
              <Plus className="w-3.5 h-3.5" />
              <span>新規案件</span>
            </button>
            <button
              type="button"
              onClick={onClose}
              className="p-1 rounded cursor-pointer"
              style={{ color: 'var(--text-muted)' }}
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        <div className="p-4 overflow-y-auto space-y-3">
          {error && (
            <div
              className="p-2.5 rounded-md border text-xs"
              style={{
                backgroundColor: 'var(--note-rose-bg)',
                borderColor: 'var(--note-rose-border)',
                color: 'var(--note-rose)',
              }}
            >
              {error}
            </div>
          )}

          {creating && (
            <form
              onSubmit={handleCreate}
              className="p-3 rounded-lg border space-y-2.5"
              style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-default)' }}
            >
              <div className="text-xs font-semibold">新しい調査案件を作成</div>
              <input
                type="text"
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="例: 2025年度デジタル庁再委託・予算精査"
                className="w-full h-8 px-2.5 rounded border text-xs outline-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              />
              <input
                type="text"
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                placeholder="説明・メモ（任意）"
                className="w-full h-8 px-2.5 rounded border text-xs outline-none"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-default)',
                  color: 'var(--text-primary)',
                }}
              />
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-1.5">
                  {NOTE_COLORS.map((c) => (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() => setColor(c.id)}
                      className="w-5 h-5 rounded-full flex items-center justify-center cursor-pointer"
                      style={{
                        backgroundColor: c.color,
                        outline: color === c.id ? '2px solid var(--text-primary)' : 'none',
                        outlineOffset: '2px',
                      }}
                      title={c.label}
                    />
                  ))}
                </div>
                <div className="flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setCreating(false)}
                    className="h-7 px-2.5 rounded border text-xs cursor-pointer"
                    style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
                  >
                    キャンセル
                  </button>
                  <button
                    type="submit"
                    disabled={busy || !name.trim()}
                    className="h-7 px-3 rounded text-xs font-semibold cursor-pointer disabled:opacity-50"
                    style={{ backgroundColor: 'var(--accent-primary)', color: '#0d1117' }}
                  >
                    作成
                  </button>
                </div>
              </div>
            </form>
          )}

          <div className="space-y-1.5">
            {projects.map((p) => {
              const style = getNoteColorStyle(p.color);
              const isActive = p.id === activeProjectId;
              return (
                <div
                  key={p.id}
                  className="p-2.5 rounded-lg border flex items-center justify-between gap-3"
                  style={{
                    backgroundColor: isActive ? style.bg : 'var(--bg-canvas)',
                    borderColor: isActive ? style.border : 'var(--border-subtle)',
                  }}
                >
                  <button
                    type="button"
                    onClick={() => {
                      onSelectProject(p.id);
                      onClose();
                    }}
                    className="flex-1 text-left min-w-0 cursor-pointer"
                  >
                    <div className="flex items-center gap-2">
                      <span
                        className="w-2.5 h-2.5 rounded-full shrink-0"
                        style={{ backgroundColor: style.color }}
                      />
                      <span className="text-xs font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                        {p.name}
                      </span>
                      {isActive && <Check className="w-3.5 h-3.5 shrink-0" style={{ color: style.color }} />}
                      <span
                        className="font-mono-ide text-[10px] px-1.5 rounded"
                        style={{ backgroundColor: 'var(--bg-surface)', color: 'var(--text-muted)' }}
                      >
                        {p.annotation_count}件
                      </span>
                    </div>
                    {p.description && (
                      <div className="text-[11px] truncate mt-0.5 pl-4" style={{ color: 'var(--text-muted)' }}>
                        {p.description}
                      </div>
                    )}
                  </button>

                  <div className="flex items-center gap-1 shrink-0">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => handleTogglePin(p)}
                      title={p.pinned ? 'ピン解除' : 'ピン留め'}
                      className="p-1.5 rounded hover:bg-white/10 cursor-pointer"
                      style={{ color: p.pinned ? style.color : 'var(--text-muted)' }}
                    >
                      <Pin className="w-3.5 h-3.5" />
                    </button>
                    {p.id !== 'default' && (
                      <>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => handleToggleArchive(p)}
                          title={p.archived ? 'アーカイブ解除' : 'アーカイブ'}
                          className="p-1.5 rounded hover:bg-white/10 cursor-pointer"
                          style={{ color: 'var(--text-muted)' }}
                        >
                          <Archive className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => handleDelete(p)}
                          title="削除"
                          className="p-1.5 rounded hover:bg-white/10 cursor-pointer"
                          style={{ color: 'var(--note-rose)' }}
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </div>
  );
}
