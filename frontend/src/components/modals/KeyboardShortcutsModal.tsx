import { useEffect } from 'react';
import { Keyboard, X } from 'lucide-react';

interface KeyboardShortcutsModalProps {
  open: boolean;
  onClose: () => void;
}

const SHORTCUT_GROUPS: Array<{
  title: string;
  items: Array<{ keys: string[]; label: string }>;
}> = [
  {
    title: 'ナビゲーション・横断検索',
    items: [
      { keys: ['⌘', 'K'], label: 'コマンドパレット / 行政事業・国会発言・法人へ移動' },
      { keys: ['⌘', 'P'], label: 'クイック移動（別ショートカット）' },
      { keys: ['⌘', '⇧', 'F'], label: 'PGroonga 横断全文検索を開く' },
      { keys: ['⌥', '←'], label: 'エディタ閲覧履歴を戻る' },
      { keys: ['⌥', '→'], label: 'エディタ閲覧履歴を進む' },
      { keys: ['⌘', 'Click'], label: '参照事業・法人・会議録を右ペイン（分割）で開く' },
    ],
  },
  {
    title: 'IDE レイアウト・パネル切替',
    items: [
      { keys: ['⌘', '⇧', 'Z'], label: 'Zen 集中リーディングモード切替' },
      { keys: ['⌘', 'B'], label: '左サイドバー開閉' },
      { keys: ['⌘', '\\'], label: '左右2ペイン分割ビュー切替' },
      { keys: ['⌘', 'J'], label: '財政・行政健全性 Linter（問題パネル）開閉' },
      { keys: ['⌘', 'I'], label: 'AI 政策・答弁 RAG アシスタント開閉' },
      { keys: ['⌘', '/'], label: 'キーボードショートカット一覧を表示' },
      { keys: ['Esc'], label: 'モーダルを閉じる / Zen モードを終了' },
    ],
  },
];

export function KeyboardShortcutsModal({ open, onClose }: KeyboardShortcutsModalProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center p-4"
      style={{ backgroundColor: 'rgba(1, 4, 9, 0.6)', backdropFilter: 'blur(2px)' }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      data-testid="keyboard-shortcuts-modal"
    >
      <div
        className="w-full max-w-2xl rounded-xl border overflow-hidden"
        style={{
          backgroundColor: 'var(--bg-surface)',
          borderColor: 'var(--border-default)',
          boxShadow: 'var(--shadow-modal)',
        }}
      >
        <div
          className="px-5 py-3.5 border-b flex items-center justify-between"
          style={{
            backgroundColor: 'var(--bg-elevated)',
            borderColor: 'var(--border-default)',
          }}
        >
          <div className="flex items-center gap-2">
            <Keyboard className="w-4 h-4" style={{ color: 'var(--accent-primary)' }} />
            <h2 className="text-sm font-bold">キーボードショートカット — KokkaiIDE</h2>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded cursor-pointer hover:opacity-80"
            style={{ color: 'var(--text-muted)' }}
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="p-5 grid grid-cols-1 md:grid-cols-2 gap-5">
          {SHORTCUT_GROUPS.map((group) => (
            <div key={group.title} className="space-y-2.5">
              <div
                className="text-[11px] font-semibold uppercase tracking-wider"
                style={{ color: 'var(--accent-primary)' }}
              >
                {group.title}
              </div>
              <div className="space-y-1.5">
                {group.items.map((item) => (
                  <div
                    key={item.label}
                    className="flex items-center justify-between gap-3 py-1.5 px-2.5 rounded-md border text-xs"
                    style={{
                      backgroundColor: 'var(--bg-canvas)',
                      borderColor: 'var(--border-subtle)',
                    }}
                  >
                    <span className="leading-snug" style={{ color: 'var(--text-secondary)' }}>
                      {item.label}
                    </span>
                    <span className="flex items-center gap-1 shrink-0 font-mono-ide text-[10.5px]">
                      {item.keys.map((k) => (
                        <kbd
                          key={k}
                          className="px-1.5 py-0.5 rounded border"
                          style={{
                            backgroundColor: 'var(--bg-surface)',
                            borderColor: 'var(--border-default)',
                            color: 'var(--text-primary)',
                          }}
                        >
                          {k}
                        </kbd>
                      ))}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          ))}
        </div>

        <div
          className="px-5 py-2.5 border-t flex items-center justify-between text-[11px]"
          style={{
            backgroundColor: 'var(--bg-elevated)',
            borderColor: 'var(--border-subtle)',
            color: 'var(--text-muted)',
          }}
        >
          <span>Windows / Linux では ⌘ を Ctrl に読み替えてください</span>
          <button
            type="button"
            onClick={onClose}
            className="h-7 px-3 rounded border text-xs font-medium cursor-pointer"
            style={{
              backgroundColor: 'var(--bg-surface)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            閉じる
          </button>
        </div>
      </div>
    </div>
  );
}
