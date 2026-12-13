import { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  BarChart3,
  Building2,
  Columns2,
  CornerDownLeft,
  FileQuestion,
  FolderKanban,
  FolderTree,
  History,
  Keyboard,
  Landmark,
  Loader2,
  Maximize2,
  Moon,
  PanelRight,
  Search,
  Sparkles,
  Sun,
  Terminal,
  Wallet,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, SearchResponse, ThemeMode } from '../../types/api';
import { formatYen } from '../../utils/format';

interface CommandAction {
  id: string;
  label: string;
  description: string;
  icon: React.ComponentType<{ className?: string; style?: React.CSSProperties }>;
  run: () => void;
}

interface PaletteHit {
  key: string;
  badge: string;
  accent: string;
  title: string;
  subtitle: string;
  rightText?: string;
  target: NavTarget;
  icon: React.ComponentType<{ className?: string; style?: React.CSSProperties }>;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
  fiscalYear: number | null;
  theme: ThemeMode;
  splitMode: boolean;
  inspectorOpen: boolean;
  aiOpen: boolean;
  problemsOpen: boolean;
  zenMode: boolean;
  onToggleTheme: () => void;
  onToggleSplit: () => void;
  onToggleInspector: () => void;
  onToggleAi: () => void;
  onToggleProblems: () => void;
  onToggleZen: () => void;
  onOpenAnalytics: () => void;
  onOpenBudgets: () => void;
  onOpenSearchSidebar: () => void;
  onOpenHistorySidebar: () => void;
  onOpenProjectManager: () => void;
  onOpenShortcuts: () => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function CommandPalette({
  open,
  onClose,
  fiscalYear,
  theme,
  splitMode,
  inspectorOpen,
  aiOpen,
  problemsOpen,
  zenMode,
  onToggleTheme,
  onToggleSplit,
  onToggleInspector,
  onToggleAi,
  onToggleProblems,
  onToggleZen,
  onOpenAnalytics,
  onOpenBudgets,
  onOpenSearchSidebar,
  onOpenHistorySidebar,
  onOpenProjectManager,
  onOpenShortcuts,
  onNavigate,
}: CommandPaletteProps) {
  const [input, setInput] = useState('');
  const [searchRes, setSearchRes] = useState<SearchResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [selectedIndex, setSelectedIndex] = useState(0);
  const inputRef = useRef<HTMLInputElement | null>(null);

  const isCommandMode = input.trim().startsWith('>') || input.trim() === '';

  const commands = useMemo<CommandAction[]>(
    () => [
      {
        id: 'open-search',
        label: 'PGroonga 横断全文検索を開く (⌘⇧F)',
        description: '行政事業・国会発言・支出先法人・質問主意書・予算書を一括検索',
        icon: Search,
        run: onOpenSearchSidebar,
      },
      {
        id: 'open-analytics',
        label: '分析ダッシュボードを開く',
        description: '省庁別予算執行・高額法人・再委託深度・国会発言トレンドを可視化',
        icon: BarChart3,
        run: onOpenAnalytics,
      },
      {
        id: 'open-budgets',
        label: '財務省予算書ビューアを開く',
        description: '一般会計・特別会計の歳出予算科目と前年度比較を閲覧',
        icon: Wallet,
        run: onOpenBudgets,
      },
      {
        id: 'toggle-problems',
        label: `財政・行政健全性 Linter を切替 (⌘J)（現在: ${problemsOpen ? '表示' : '非表示'}）`,
        description: '多重再委託・高額一者応札・低執行率・KPI乖離の警告一覧を表示',
        icon: AlertTriangle,
        run: onToggleProblems,
      },
      {
        id: 'toggle-ai',
        label: `AI 政策・答弁 RAG アシスタントを切替 (⌘I)（現在: ${aiOpen ? '表示' : '非表示'}）`,
        description: '根拠データ付き政策分析と答弁ドラフト整合性チェッカーを開く',
        icon: Sparkles,
        run: onToggleAi,
      },
      {
        id: 'toggle-split',
        label: `左右2ペイン分割ビューを切替 (⌘\\)（現在: ${splitMode ? '分割中' : '単一'}）`,
        description: '行政事業と国会会議録・法人逆引きを並べて精査',
        icon: Columns2,
        run: onToggleSplit,
      },
      {
        id: 'toggle-inspector',
        label: `右インスペクタを切替（現在: ${inspectorOpen ? '表示' : '非表示'}）`,
        description: '逆参照リンクと案件リサーチノートパネルを開閉',
        icon: PanelRight,
        run: onToggleInspector,
      },
      {
        id: 'toggle-zen',
        label: `Zen 集中モードを切替 (⌘⇧Z)（現在: ${zenMode ? 'ON' : 'OFF'}）`,
        description: '周辺パネルを隠してエディタに集中',
        icon: Maximize2,
        run: onToggleZen,
      },
      {
        id: 'toggle-theme',
        label:
          theme === 'dark'
            ? 'テーマ切替 → ライト（白書紙面）'
            : 'テーマ切替 → ダーク IDE',
        description: 'カラーテーマを切り替え',
        icon: theme === 'dark' ? Sun : Moon,
        run: onToggleTheme,
      },
      {
        id: 'open-projects',
        label: '調査案件（ワークスペース）管理を開く',
        description: 'リサーチ案件の作成・編集・切替・アーカイブ',
        icon: FolderKanban,
        run: onOpenProjectManager,
      },
      {
        id: 'open-history',
        label: '検索・閲覧履歴を開く',
        description: '過去の調査・検索ログを確認して再オープン',
        icon: History,
        run: onOpenHistorySidebar,
      },
      {
        id: 'open-shortcuts',
        label: 'キーボードショートカット一覧 (⌘/)',
        description: 'KokkaiIDE のショートカット一覧を表示',
        icon: Keyboard,
        run: onOpenShortcuts,
      },
    ],
    [
      theme,
      splitMode,
      inspectorOpen,
      aiOpen,
      problemsOpen,
      zenMode,
      onToggleTheme,
      onToggleSplit,
      onToggleInspector,
      onToggleAi,
      onToggleProblems,
      onToggleZen,
      onOpenAnalytics,
      onOpenBudgets,
      onOpenSearchSidebar,
      onOpenHistorySidebar,
      onOpenProjectManager,
      onOpenShortcuts,
    ]
  );

  useEffect(() => {
    if (open) {
      setInput('');
      setSearchRes(null);
      setSelectedIndex(0);
      setTimeout(() => inputRef.current?.focus(), 10);
    }
  }, [open]);

  const trimmed = input.trim();
  const isPureSearch = trimmed.length > 0 && !trimmed.startsWith('>');

  useEffect(() => {
    if (!open || !isPureSearch) {
      setSearchRes(null);
      setLoading(false);
      return;
    }
    const controller = new AbortController();
    const timer = setTimeout(() => {
      setLoading(true);
      api
        .search(
          {
            q: trimmed,
            scope: 'all',
            fiscal_year: fiscalYear ?? undefined,
            limit: 5,
          },
          controller.signal
        )
        .then((res) => {
          setSearchRes(res);
          setSelectedIndex(0);
        })
        .catch(() => {})
        .finally(() => setLoading(false));
    }, 180);

    return () => {
      clearTimeout(timer);
      controller.abort();
    };
  }, [open, isPureSearch, trimmed, fiscalYear]);

  const filteredCommands = useMemo(() => {
    if (!isCommandMode) return [];
    const q = trimmed.startsWith('>') ? trimmed.slice(1).trim().toLowerCase() : '';
    if (!q) return commands;
    return commands.filter(
      (c) => c.label.toLowerCase().includes(q) || c.description.toLowerCase().includes(q)
    );
  }, [isCommandMode, trimmed, commands]);

  const hits = useMemo<PaletteHit[]>(() => {
    if (!searchRes) return [];
    const out: PaletteHit[] = [];

    for (const p of searchRes.results.projects) {
      out.push({
        key: `proj:${p.fiscal_year}:${p.project_id}`,
        badge: `RS FY${p.fiscal_year}`,
        accent: 'var(--accent-primary)',
        title: p.project_name,
        subtitle: `${p.ministry}${p.bureau ? ` / ${p.bureau}` : ''} · #${p.project_id}`,
        rightText: formatYen(p.total_budget),
        target: {
          kind: 'project',
          id: p.project_id,
          title: p.project_name,
          fiscalYear: p.fiscal_year,
        },
        icon: FolderTree,
      });
    }

    for (const r of searchRes.results.recipients) {
      out.push({
        key: `rec:${r.corporate_number}`,
        badge: '支出先法人',
        accent: 'var(--accent-recipient)',
        title: r.recipient_name,
        subtitle: `法人番号 ${r.corporate_number} · ${r.ministry_count}省庁 ${r.project_count}事業`,
        rightText: formatYen(r.total_amount),
        target: {
          kind: 'recipient',
          id: r.corporate_number,
          title: r.recipient_name,
        },
        icon: Building2,
      });
    }

    for (const s of searchRes.results.speeches) {
      out.push({
        key: `sp:${s.speech_id}`,
        badge: `${s.house} ${s.meeting_name}`,
        accent: 'var(--accent-diet)',
        title: `${s.speaker}${s.speaker_position ? ` (${s.speaker_position})` : ''}`,
        subtitle: `第${s.session_number}回国会 · ${s.meeting_date} · ${s.speaker_group}`,
        target: {
          kind: 'speech',
          id: s.speech_id,
          title: `${s.speaker} (${s.meeting_name})`,
        },
        icon: Landmark,
      });
    }

    for (const q of searchRes.results.questions) {
      out.push({
        key: `q:${q.question_id}`,
        badge: `質問主意書 #${q.question_number}`,
        accent: 'var(--accent-question)',
        title: q.title,
        subtitle: `${q.house} 第${q.session_number}回 · ${q.submitter} · ${q.submitted_date}`,
        target: {
          kind: 'question',
          id: q.question_id,
          title: q.title,
        },
        icon: FileQuestion,
      });
    }

    for (const b of searchRes.results.budgets) {
      out.push({
        key: `bud:${b.id}`,
        badge: `予算書 FY${b.fiscal_year}`,
        accent: 'var(--accent-budget)',
        title: `${b.item_name}${b.subitem_name ? ` / ${b.subitem_name}` : ''}`,
        subtitle: `${b.ministry} · ${b.account_type} (${b.budget_type})`,
        rightText: formatYen(b.amount),
        target: {
          kind: 'budgets',
          id: `budgets-${b.fiscal_year}`,
          title: `財務省予算書 FY${b.fiscal_year}`,
          fiscalYear: b.fiscal_year,
          budgetMinistry: b.ministry,
          budgetQuery: b.item_name,
        },
        icon: Wallet,
      });
    }

    return out;
  }, [searchRes]);

  if (!open) return null;

  const listLen = isPureSearch ? hits.length : filteredCommands.length;

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      onClose();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (listLen > 0) setSelectedIndex((i) => (i + 1) % listLen);
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (listLen > 0) setSelectedIndex((i) => (i - 1 + listLen) % listLen);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      const toSide = e.metaKey || e.ctrlKey;
      if (isPureSearch) {
        const hit = hits[selectedIndex];
        if (hit) {
          onNavigate(hit.target, toSide);
          onClose();
        }
      } else {
        const cmd = filteredCommands[selectedIndex];
        if (cmd) {
          cmd.run();
          onClose();
        }
      }
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center pt-[11vh] px-4"
      style={{ backgroundColor: 'rgba(1, 4, 9, 0.58)', backdropFilter: 'blur(2px)' }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      data-testid="command-palette"
    >
      <div
        className="w-full max-w-2xl rounded-xl overflow-hidden flex flex-col border"
        style={{
          backgroundColor: 'var(--bg-elevated)',
          borderColor: 'var(--border-default)',
          boxShadow: 'var(--shadow-modal)',
        }}
      >
        <div
          className="px-3.5 py-2.5 border-b flex items-center gap-2.5"
          style={{ borderColor: 'var(--border-default)' }}
        >
          {isPureSearch ? (
            <Search className="w-4 h-4 shrink-0" style={{ color: 'var(--accent-ref)' }} />
          ) : (
            <Terminal className="w-4 h-4 shrink-0" style={{ color: 'var(--accent-def)' }} />
          )}

          <input
            ref={inputRef}
            type="text"
            value={input}
            onChange={(e) => setInput(e.target.value)}
            onKeyDown={handleKeyDown}
            placeholder="キーワードで事業・国会発言・法人・予算書を即検索 / 「>」で IDE コマンド…"
            className="flex-1 bg-transparent text-sm outline-none"
            style={{ color: 'var(--text-primary)' }}
          />

          {loading && (
            <Loader2 className="w-4 h-4 animate-spin shrink-0" style={{ color: 'var(--text-muted)' }} />
          )}

          <kbd
            className="font-mono-ide text-[10px] px-1.5 py-0.5 rounded border shrink-0"
            style={{
              backgroundColor: 'var(--bg-surface)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-muted)',
            }}
          >
            ESC
          </kbd>
        </div>

        <div className="max-h-[58vh] overflow-y-auto p-1.5 space-y-0.5">
          {!isPureSearch ? (
            <>
              <div
                className="px-2.5 py-1 flex items-center justify-between text-[10.5px]"
                style={{ color: 'var(--text-muted)' }}
              >
                <span>IDE コマンド（文字を入力すると PGroonga 横断検索に切り替わります）</span>
                <span className="font-mono-ide">⌘+Enter: 分割表示</span>
              </div>
              {filteredCommands.map((cmd, idx) => {
                const Icon = cmd.icon;
                const active = idx === selectedIndex;
                return (
                  <button
                    key={cmd.id}
                    type="button"
                    onMouseEnter={() => setSelectedIndex(idx)}
                    onClick={() => {
                      cmd.run();
                      onClose();
                    }}
                    className="w-full text-left px-3 py-2 rounded-lg flex items-center justify-between gap-3 cursor-pointer"
                    style={{
                      backgroundColor: active ? 'var(--accent-ref-bg)' : 'transparent',
                    }}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <Icon
                        className="w-4 h-4 shrink-0"
                        style={{ color: active ? 'var(--accent-ref)' : 'var(--text-secondary)' }}
                      />
                      <div className="min-w-0">
                        <div className="text-xs font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                          {cmd.label}
                        </div>
                        <div className="text-[11px] truncate" style={{ color: 'var(--text-muted)' }}>
                          {cmd.description}
                        </div>
                      </div>
                    </div>
                    {active && (
                      <CornerDownLeft className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-ref)' }} />
                    )}
                  </button>
                );
              })}
            </>
          ) : (
            <>
              <div
                className="px-2.5 py-1 flex items-center justify-between text-[10.5px]"
                style={{ color: 'var(--text-muted)' }}
              >
                <span>
                  PGroonga 横断検索結果
                  {searchRes ? ` (${searchRes.total.toLocaleString('ja-JP')}件 · ${searchRes.latency_ms}ms)` : ''}
                </span>
                <span className="font-mono-ide">⌘+Click / ⌘+Enter: 分割表示</span>
              </div>

              {hits.length === 0 && !loading ? (
                <div className="py-8 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                  「{trimmed}」に一致するデータが見つかりません
                </div>
              ) : (
                hits.map((hit, idx) => {
                  const Icon = hit.icon;
                  const active = idx === selectedIndex;
                  return (
                    <button
                      key={hit.key}
                      type="button"
                      onMouseEnter={() => setSelectedIndex(idx)}
                      onClick={(e) => {
                        onNavigate(hit.target, e.metaKey || e.ctrlKey);
                        onClose();
                      }}
                      className="w-full text-left px-3 py-2 rounded-lg flex items-center justify-between gap-2 cursor-pointer"
                      style={{
                        backgroundColor: active ? 'var(--bg-hover)' : 'transparent',
                      }}
                    >
                      <div className="flex items-center gap-2.5 min-w-0">
                        <Icon className="w-4 h-4 shrink-0" style={{ color: hit.accent }} />
                        <div className="min-w-0">
                          <div className="flex items-center gap-1.5">
                            <span
                              className="px-1.5 py-0.2 rounded text-[9.5px] font-mono-ide font-semibold shrink-0"
                              style={{
                                backgroundColor: 'var(--bg-surface)',
                                color: hit.accent,
                                border: '1px solid var(--border-subtle)',
                              }}
                            >
                              {hit.badge}
                            </span>
                            <span className="text-xs font-semibold truncate" style={{ color: 'var(--text-primary)' }}>
                              {hit.title}
                            </span>
                          </div>
                          <div className="text-[10.5px] truncate" style={{ color: 'var(--text-muted)' }}>
                            {hit.subtitle}
                          </div>
                        </div>
                      </div>
                      {hit.rightText && (
                        <span
                          className="font-mono-ide text-[11px] font-semibold shrink-0"
                          style={{ color: 'var(--accent-budget)' }}
                        >
                          {hit.rightText}
                        </span>
                      )}
                    </button>
                  );
                })
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
