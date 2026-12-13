import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  Building2,
  FolderTree,
  Landmark,
  Loader2,
  MapPin,
  StickyNote,
} from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, RecipientDetailResponse } from '../../types/api';
import { formatDateShort, formatNumber, formatYen } from '../../utils/format';

interface RecipientViewerProps {
  corporateNumber: string;
  fiscalYear: number | null;
  onLoadedDetail?: (detail: RecipientDetailResponse) => void;
  onQuickAddNote: (quoteText: string, anchorLine: number) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function RecipientViewer({
  corporateNumber,
  fiscalYear,
  onLoadedDetail,
  onQuickAddNote,
  onNavigate,
}: RecipientViewerProps) {
  const [selectedYear, setSelectedYear] = useState<number | null>(fiscalYear);
  const [data, setData] = useState<RecipientDetailResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setSelectedYear(fiscalYear);
  }, [corporateNumber, fiscalYear]);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getRecipientDetail(corporateNumber, selectedYear, controller.signal)
      .then((res) => {
        setData(res);
        onLoadedDetail?.(res);
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '法人逆引き情報の取得に失敗しました');
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [corporateNumber, selectedYear]);

  if (loading && !data) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>全省庁横断で法人への支出実績を集計中…</span>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-2">
        <div className="text-sm font-semibold" style={{ color: 'var(--note-rose)' }}>
          支出先法人データが見つかりません
        </div>
        <div className="text-xs font-mono-ide" style={{ color: 'var(--text-muted)' }}>
          {error || `法人番号: ${corporateNumber}`}
        </div>
      </div>
    );
  }

  const s = data.summary;
  const sbPct = s.single_bid_ratio !== null ? Math.round(s.single_bid_ratio * 100) : null;
  const maxMinistryAmt = Math.max(1, ...data.by_ministry.map((m) => m.total_amount));

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full overflow-hidden">
      {/* Header */}
      <div
        className="px-4 py-3 border-b space-y-2 shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-start justify-between gap-3 flex-wrap">
          <div className="space-y-1 min-w-0">
            <div className="flex items-center gap-2 text-[11px] font-mono-ide">
              <span
                className="px-1.5 py-0.5 rounded font-semibold"
                style={{
                  backgroundColor: 'var(--accent-recipient-bg)',
                  color: 'var(--accent-recipient)',
                }}
              >
                FIND ALL REFERENCES · 法人番号 {data.corporate_number}
              </span>
              {data.location && (
                <span className="inline-flex items-center gap-0.5" style={{ color: 'var(--text-muted)' }}>
                  <MapPin className="w-3 h-3" />
                  {data.location}
                </span>
              )}
            </div>
            <div className="flex items-center gap-2">
              <Building2 className="w-5 h-5 shrink-0" style={{ color: 'var(--accent-recipient)' }} />
              <h1 className="text-base font-bold truncate">{data.recipient_name}</h1>
            </div>
            {data.aliases.length > 0 && (
              <div className="text-[11px]" style={{ color: 'var(--text-muted)' }}>
                表記ゆれ・別表記: {data.aliases.join(' / ')}
              </div>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            <button
              type="button"
              onClick={() => setSelectedYear(null)}
              className="px-2 py-0.5 rounded border font-mono-ide text-[11px] cursor-pointer"
              style={{
                backgroundColor: selectedYear === null ? 'var(--accent-recipient-bg)' : 'var(--bg-canvas)',
                borderColor:
                  selectedYear === null ? 'var(--accent-recipient-border)' : 'var(--border-default)',
                color: selectedYear === null ? 'var(--accent-recipient)' : 'var(--text-secondary)',
              }}
            >
              全年度
            </button>
            {data.by_fiscal_year.map((y) => (
              <button
                key={y.fiscal_year}
                type="button"
                onClick={() => setSelectedYear(y.fiscal_year)}
                className="px-2 py-0.5 rounded border font-mono-ide text-[11px] cursor-pointer"
                style={{
                  backgroundColor:
                    selectedYear === y.fiscal_year ? 'var(--accent-recipient-bg)' : 'var(--bg-canvas)',
                  borderColor:
                    selectedYear === y.fiscal_year
                      ? 'var(--accent-recipient-border)'
                      : 'var(--border-default)',
                  color:
                    selectedYear === y.fiscal_year
                      ? 'var(--accent-recipient)'
                      : 'var(--text-secondary)',
                }}
              >
                FY{y.fiscal_year}
              </button>
            ))}
            <button
              type="button"
              onClick={() =>
                onQuickAddNote(
                  `${data.recipient_name} (${data.corporate_number}): 合計 ${formatYen(s.total_amount)} (${s.ministry_count}省庁 ${s.project_count}事業)`,
                  1
                )
              }
              className="h-6 px-2 rounded border text-[11px] inline-flex items-center gap-1 cursor-pointer hover:bg-white/5"
              style={{ borderColor: 'var(--border-default)', color: 'var(--note-amber)' }}
            >
              <StickyNote className="w-3 h-3" />
              メモ
            </button>
          </div>
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-4 space-y-5">
        {/* KPI Cards */}
        <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
          <div className="p-3 rounded-lg border space-y-1" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>全省庁 受注総額</div>
            <div className="text-lg font-bold font-mono-ide" style={{ color: 'var(--accent-budget)' }}>
              {formatYen(s.total_amount)}
            </div>
            <div className="text-[10px] font-mono-ide" style={{ color: 'var(--text-muted)' }}>
              明細 {formatNumber(s.record_count)}件
            </div>
          </div>

          <div className="p-3 rounded-lg border space-y-1" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>関係省庁 / 事業数</div>
            <div className="text-lg font-bold font-mono-ide" style={{ color: 'var(--text-primary)' }}>
              {s.ministry_count}省庁 · {s.project_count}事業
            </div>
            <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
              対象年度 {data.by_fiscal_year.map((y) => `FY${y.fiscal_year}`).join(', ')}
            </div>
          </div>

          <div className="p-3 rounded-lg border space-y-1.5" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="flex items-center justify-between text-[10.5px]">
              <span style={{ color: 'var(--text-muted)' }}>一者応札・随契比率</span>
              <span
                className="font-mono-ide font-bold"
                style={{ color: (sbPct ?? 0) >= 50 ? 'var(--note-rose)' : 'var(--note-amber)' }}
              >
                {sbPct !== null ? `${sbPct}%` : '—'}
              </span>
            </div>
            <div className="text-sm font-bold font-mono-ide" style={{ color: 'var(--text-primary)' }}>
              {formatYen(s.single_bid_amount)} ({s.single_bid_count}件)
            </div>
            <div className="h-1.5 rounded-full overflow-hidden" style={{ backgroundColor: 'var(--bg-hover)' }}>
              <div
                className="h-full rounded-full"
                style={{
                  width: `${Math.min(100, sbPct ?? 0)}%`,
                  backgroundColor: (sbPct ?? 0) >= 50 ? 'var(--note-rose)' : 'var(--note-amber)',
                }}
              />
            </div>
          </div>

          <div className="p-3 rounded-lg border space-y-1" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>関連国会言及 / 警告</div>
            <div className="text-lg font-bold font-mono-ide" style={{ color: 'var(--text-primary)' }}>
              {data.related_speeches.length}発言 / {data.diagnostics.length}警告
            </div>
            <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
              クロスリファレンス解析済
            </div>
          </div>
        </div>

        {/* Breakdown Grid: By Ministry & Contract Methods */}
        <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
          <div className="rounded-lg border p-3.5 space-y-2.5" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="text-xs font-semibold">省庁別 支出内訳</div>
            <div className="space-y-2">
              {data.by_ministry.map((m) => (
                <div key={m.ministry} className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-medium truncate">{m.ministry}</span>
                    <span className="font-mono-ide text-[11px] shrink-0">
                      <strong style={{ color: 'var(--accent-budget)' }}>{formatYen(m.total_amount)}</strong>
                      <span className="ml-1.5" style={{ color: 'var(--text-muted)' }}>({m.project_count}事業)</span>
                    </span>
                  </div>
                  <div className="h-1.5 rounded-full overflow-hidden" style={{ backgroundColor: 'var(--bg-hover)' }}>
                    <div
                      className="h-full rounded-full"
                      style={{
                        width: `${Math.max(2, (m.total_amount / maxMinistryAmt) * 100)}%`,
                        backgroundColor: 'var(--accent-recipient)',
                      }}
                    />
                  </div>
                </div>
              ))}
            </div>
          </div>

          <div className="rounded-lg border p-3.5 space-y-2.5" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="text-xs font-semibold">契約方式別 内訳（一般競争 vs 随意契約）</div>
            <div className="space-y-1.5">
              {s.contract_methods.map((cm) => {
                const isDiscretionary = cm.method.includes('随意') || cm.method.includes('一者');
                return (
                  <div
                    key={cm.method}
                    className="p-2 rounded border flex items-center justify-between gap-2 text-xs"
                    style={{
                      backgroundColor: 'var(--bg-canvas)',
                      borderColor: isDiscretionary ? 'var(--note-amber-border)' : 'var(--border-subtle)',
                    }}
                  >
                    <span className="truncate font-medium" style={{ color: isDiscretionary ? 'var(--note-amber)' : 'var(--text-primary)' }}>
                      {cm.method || '不明'}
                    </span>
                    <span className="font-mono-ide text-[11px] shrink-0">
                      {formatYen(cm.amount)} · {cm.count}件
                    </span>
                  </div>
                );
              })}
            </div>
          </div>
        </div>

        {/* All References Table */}
        <div className="rounded-lg border overflow-hidden" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
          <div className="px-3.5 py-2 border-b flex items-center justify-between" style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}>
            <span className="text-xs font-semibold">全支出元事業一覧 (References)</span>
            <span className="font-mono-ide text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
              {data.references.length}件 · クリックで事業を開く
            </span>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-xs border-collapse">
              <thead>
                <tr className="text-[10.5px] border-b" style={{ backgroundColor: 'var(--bg-gutter)', borderColor: 'var(--border-subtle)', color: 'var(--text-muted)' }}>
                  <th className="text-left px-3 py-2 w-16">年度</th>
                  <th className="text-left px-3 py-2">所管省庁・事業名</th>
                  <th className="text-left px-3 py-2 w-32">ブロック / 深度</th>
                  <th className="text-left px-3 py-2 w-36">契約方式</th>
                  <th className="text-right px-3 py-2 w-28">支出額</th>
                </tr>
              </thead>
              <tbody className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                {data.references.map((ref, idx) => (
                  <tr
                    key={`${ref.fiscal_year}:${ref.project_id}:${ref.block_id}:${idx}`}
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'project',
                          id: ref.project_id,
                          title: ref.project_name,
                          fiscalYear: ref.fiscal_year,
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="hover:bg-white/5 cursor-pointer"
                    style={{ borderColor: 'var(--border-subtle)' }}
                  >
                    <td className="px-3 py-2 font-mono-ide" style={{ color: 'var(--text-muted)' }}>
                      FY{ref.fiscal_year}
                    </td>
                    <td className="px-3 py-2">
                      <div className="inline-flex items-center gap-1.5 font-semibold" style={{ color: 'var(--accent-primary)' }}>
                        <FolderTree className="w-3.5 h-3.5 shrink-0" />
                        <span>{ref.project_name}</span>
                      </div>
                      <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                        {ref.ministry}
                        {ref.bureau ? ` / ${ref.bureau}` : ''} · #{ref.project_id}
                      </div>
                    </td>
                    <td className="px-3 py-2 font-mono-ide text-[10.5px]">
                      <div>{ref.block_id || '—'} {ref.block_name}</div>
                      <div style={{ color: ref.subcontract_depth >= 3 ? 'var(--note-amber)' : 'var(--text-muted)' }}>
                        深度 L{ref.subcontract_depth}
                      </div>
                    </td>
                    <td className="px-3 py-2">
                      <span
                        className="inline-block px-1.5 py-0.5 rounded text-[10.5px]"
                        style={{
                          backgroundColor: ref.is_single_bid ? 'var(--note-rose-bg)' : 'var(--bg-canvas)',
                          color: ref.is_single_bid ? 'var(--note-rose)' : 'var(--text-secondary)',
                        }}
                      >
                        {ref.contract_method || '—'}
                      </span>
                    </td>
                    <td className="px-3 py-2 text-right font-mono-ide font-semibold" style={{ color: 'var(--accent-budget)' }}>
                      {formatYen(ref.amount)}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>

        {/* Related Diet Speeches */}
        {data.related_speeches.length > 0 && (
          <div className="rounded-lg border overflow-hidden" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="px-3.5 py-2 border-b flex items-center gap-1.5 text-xs font-semibold" style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}>
              <Landmark className="w-3.5 h-3.5" style={{ color: 'var(--accent-diet)' }} />
              <span>この法人に言及した国会発言 ({data.related_speeches.length}件)</span>
            </div>
            <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
              {data.related_speeches.map((sp) => (
                <button
                  key={sp.speech_id}
                  type="button"
                  onClick={(e) =>
                    onNavigate(
                      { kind: 'speech', id: sp.speech_id, title: `${sp.speaker} (${sp.meeting_name})` },
                      e.metaKey || e.ctrlKey
                    )
                  }
                  className="w-full text-left px-3.5 py-2.5 hover:bg-white/5 cursor-pointer space-y-1"
                >
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-semibold">
                      {sp.speaker} <span className="font-normal text-[11px]" style={{ color: 'var(--text-muted)' }}>({sp.house} {sp.meeting_name})</span>
                    </span>
                    <span className="font-mono-ide text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                      {formatDateShort(sp.meeting_date)}
                    </span>
                  </div>
                  <div className="text-[11.5px] line-clamp-2" style={{ color: 'var(--text-secondary)' }}>
                    {sp.snippet}
                  </div>
                </button>
              ))}
            </div>
          </div>
        )}

        {/* Diagnostics */}
        {data.diagnostics.length > 0 && (
          <div className="rounded-lg border overflow-hidden" style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}>
            <div className="px-3.5 py-2 border-b flex items-center gap-1.5 text-xs font-semibold" style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}>
              <AlertTriangle className="w-3.5 h-3.5" style={{ color: 'var(--note-amber)' }} />
              <span>関連 Linter 警告 ({data.diagnostics.length}件)</span>
            </div>
            <div className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
              {data.diagnostics.map((d) => (
                <div key={d.id} className="px-3.5 py-2 text-xs space-y-0.5">
                  <div className="font-semibold">{d.title}</div>
                  <div className="text-[11px]" style={{ color: 'var(--text-muted)' }}>{d.detail}</div>
                </div>
              ))}
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
