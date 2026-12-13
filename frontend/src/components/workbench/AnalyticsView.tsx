import { useEffect, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  BarChart3,
  Building2,
  Landmark,
  Loader2,
  Network,
} from 'lucide-react';
import { api } from '../../api/client';
import type { AnalyticsOverviewResponse, NavTarget } from '../../types/api';
import {
  formatNumber,
  formatRate,
  formatYen,
  getExecutionRateColor,
  getRuleLabel,
} from '../../utils/format';

interface AnalyticsViewProps {
  fiscalYear: number | null;
  onChangeFiscalYear: (fy: number | null) => void;
  onReturnToEditor: () => void;
  onOpenRuleInProblems: (ruleCode: string) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function AnalyticsView({
  fiscalYear,
  onChangeFiscalYear,
  onReturnToEditor,
  onOpenRuleInProblems,
  onNavigate,
}: AnalyticsViewProps) {
  const [data, setData] = useState<AnalyticsOverviewResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [hoveredMonth, setHoveredMonth] = useState<{
    month: string;
    speech_count: number;
    meeting_count: number;
  } | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getAnalyticsOverview(fiscalYear, controller.signal)
      .then((res) => setData(res))
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '分析データの取得に失敗しました');
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [fiscalYear]);

  if (loading && !data) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>省庁別予算・再委託・国会審議トレンドを集計中…</span>
      </div>
    );
  }

  if (error || !data) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-3">
        <div className="text-sm font-semibold" style={{ color: 'var(--note-rose)' }}>
          分析ダッシュボードを読み込めませんでした
        </div>
        <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
          {error}
        </div>
        <button
          type="button"
          onClick={onReturnToEditor}
          className="h-7 px-3 rounded border text-xs cursor-pointer"
          style={{ borderColor: 'var(--border-default)' }}
        >
          エディタに戻る
        </button>
      </div>
    );
  }

  const maxMinBudget = Math.max(1, ...data.ministry_budgets.map((m) => m.total_budget));
  const maxDepthProj = Math.max(1, ...data.subcontract_depth_distribution.map((d) => d.project_count));
  const maxMonthSpeeches = Math.max(1, ...data.speech_trends_by_month.map((m) => m.speech_count));

  return (
    <div className="flex-1 flex flex-col min-h-0 h-full overflow-hidden" style={{ backgroundColor: 'var(--bg-canvas)' }}>
      {/* Header */}
      <div
        className="px-5 py-3 border-b flex items-center justify-between gap-3 flex-wrap shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center gap-2.5">
          <button
            type="button"
            onClick={onReturnToEditor}
            className="h-7 px-2 rounded border text-xs inline-flex items-center gap-1 cursor-pointer hover:bg-white/5"
            style={{ borderColor: 'var(--border-default)', color: 'var(--text-secondary)' }}
          >
            <ArrowLeft className="w-3.5 h-3.5" />
            エディタ
          </button>
          <BarChart3 className="w-4 h-4" style={{ color: 'var(--accent-primary)' }} />
          <h1 className="text-sm font-bold">行政事業・財政・国会審議 横断分析ダッシュボード</h1>
        </div>

        <div className="flex items-center gap-1.5">
          {data.available_years.map((y) => {
            const active = (data.fiscal_year ?? fiscalYear) === y;
            return (
              <button
                key={y}
                type="button"
                onClick={() => onChangeFiscalYear(y)}
                className="px-2.5 py-1 rounded border font-mono-ide text-xs font-semibold cursor-pointer"
                style={{
                  backgroundColor: active ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
                  borderColor: active ? 'var(--accent-ref-border)' : 'var(--border-default)',
                  color: active ? 'var(--accent-primary)' : 'var(--text-secondary)',
                }}
              >
                FY{y}
              </button>
            );
          })}
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-5 space-y-5">
        {/* Top KPI Cards */}
        <div className="grid grid-cols-2 md:grid-cols-3 xl:grid-cols-6 gap-3">
          {[
            { label: '対象行政事業', value: `${formatNumber(data.summary.total_projects)}事業`, color: 'var(--accent-primary)' },
            { label: '歳出予算現額 合計', value: formatYen(data.summary.total_budget), color: 'var(--accent-budget)' },
            { label: '執行額 合計', value: formatYen(data.summary.total_execution), color: 'var(--text-primary)' },
            {
              label: '全体執行率',
              value: formatRate(data.summary.overall_execution_rate),
              color: getExecutionRateColor(data.summary.overall_execution_rate),
            },
            { label: '収録国会発言', value: `${formatNumber(data.summary.total_speeches)}件`, color: 'var(--accent-diet)' },
            { label: '健全性 Linter 警告', value: `${formatNumber(data.summary.total_diagnostics)}件`, color: 'var(--note-amber)' },
          ].map((c) => (
            <div
              key={c.label}
              className="p-3 rounded-xl border"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>{c.label}</div>
              <div className="text-base font-bold font-mono-ide mt-1" style={{ color: c.color }}>
                {c.value}
              </div>
            </div>
          ))}
        </div>

        {/* Row 1: Ministry Budget vs Execution & Top Recipients */}
        <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
          {/* Ministry Budget vs Execution */}
          <section
            className="rounded-xl border p-4 space-y-3"
            style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-xs font-bold">省庁別 予算現額 vs 執行額 (FY{data.fiscal_year})</h2>
              <div className="flex items-center gap-3 text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                <span className="inline-flex items-center gap-1">
                  <span className="w-2.5 h-2 rounded-xs inline-block" style={{ backgroundColor: 'var(--accent-ref-bg)', border: '1px solid var(--accent-primary)' }} />
                  予算
                </span>
                <span className="inline-flex items-center gap-1">
                  <span className="w-2.5 h-2 rounded-xs inline-block" style={{ backgroundColor: 'var(--accent-budget)' }} />
                  執行額
                </span>
              </div>
            </div>

            {data.ministry_budgets.length === 0 ? (
              <div className="py-8 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                データがありません
              </div>
            ) : (
              <div className="space-y-2.5 max-h-[360px] overflow-y-auto pr-1">
                {data.ministry_budgets.slice(0, 15).map((m) => {
                  const budgetPct = Math.max(2, (m.total_budget / maxMinBudget) * 100);
                  const execPctOfMax = Math.max(1, (m.total_execution / maxMinBudget) * 100);
                  return (
                    <div key={m.ministry} className="space-y-1">
                      <div className="flex items-center justify-between gap-2 text-xs">
                        <span className="font-medium truncate">
                          {m.ministry}{' '}
                          <span className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                            ({m.project_count})
                          </span>
                        </span>
                        <span className="font-mono-ide text-[11px] shrink-0">
                          <span style={{ color: 'var(--text-secondary)' }}>{formatYen(m.total_budget)}</span>
                          {' · '}
                          <strong style={{ color: getExecutionRateColor(m.execution_rate) }}>
                            {formatRate(m.execution_rate)}
                          </strong>
                        </span>
                      </div>
                      <div className="relative h-2.5 rounded-full overflow-hidden" style={{ backgroundColor: 'var(--bg-canvas)' }}>
                        <div
                          className="absolute inset-y-0 left-0 rounded-full"
                          style={{
                            width: `${budgetPct}%`,
                            backgroundColor: 'var(--accent-ref-bg)',
                            border: '1px solid var(--accent-ref-border)',
                          }}
                        />
                        <div
                          className="absolute inset-y-0 left-0 rounded-full"
                          style={{
                            width: `${Math.min(budgetPct, execPctOfMax)}%`,
                            backgroundColor: 'var(--accent-budget)',
                          }}
                        />
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </section>

          {/* Top Recipients */}
          <section
            className="rounded-xl border p-4 space-y-3"
            style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-xs font-bold flex items-center gap-1.5">
                <Building2 className="w-3.5 h-3.5" style={{ color: 'var(--accent-recipient)' }} />
                高額支出先法人ランキング（クリックで逆引き）
              </h2>
              <span className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                全省庁合算
              </span>
            </div>

            {data.top_recipients.length === 0 ? (
              <div className="py-8 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                支出先データがありません
              </div>
            ) : (
              <div className="space-y-1.5 max-h-[360px] overflow-y-auto pr-1">
                {data.top_recipients.slice(0, 15).map((r, idx) => {
                  const sbPct = r.single_bid_ratio !== null ? Math.round(r.single_bid_ratio * 100) : null;
                  return (
                    <button
                      key={r.corporate_number}
                      type="button"
                      onClick={(e) =>
                        onNavigate(
                          {
                            kind: 'recipient',
                            id: r.corporate_number,
                            title: r.recipient_name,
                            fiscalYear: data.fiscal_year,
                          },
                          e.metaKey || e.ctrlKey
                        )
                      }
                      className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer flex items-center justify-between gap-2"
                      style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                    >
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="font-mono-ide text-[10.5px] w-5 text-right shrink-0" style={{ color: 'var(--text-muted)' }}>
                          {idx + 1}.
                        </span>
                        <div className="min-w-0">
                          <div className="text-xs font-semibold truncate">{r.recipient_name}</div>
                          <div className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                            {r.corporate_number} · {r.ministry_count}省庁 {r.project_count}事業
                            {sbPct !== null ? ` · 一者/随契 ${sbPct}%` : ''}
                          </div>
                        </div>
                      </div>
                      <span className="font-mono-ide text-xs font-bold shrink-0" style={{ color: 'var(--accent-budget)' }}>
                        {formatYen(r.total_amount)}
                      </span>
                    </button>
                  );
                })}
              </div>
            )}
          </section>
        </div>

        {/* Row 2: Subcontract Depth Distribution & Deepest Subcontract Projects */}
        <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
          <section
            className="rounded-xl border p-4 space-y-3"
            style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
          >
            <h2 className="text-xs font-bold flex items-center gap-1.5">
              <Network className="w-3.5 h-3.5" style={{ color: 'var(--accent-fund)' }} />
              再委託階層（Subcontract Depth）分布
            </h2>
            {data.subcontract_depth_distribution.length === 0 ? (
              <div className="py-8 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                再委託階層データがありません
              </div>
            ) : (
              <div className="space-y-2.5">
                {data.subcontract_depth_distribution.map((d) => (
                  <div key={d.depth} className="space-y-1">
                    <div className="flex items-center justify-between text-xs font-mono-ide">
                      <span
                        className="font-semibold"
                        style={{ color: d.depth >= 3 ? 'var(--note-rose)' : 'var(--text-primary)' }}
                      >
                        深度 {d.depth} 階層
                      </span>
                      <span style={{ color: 'var(--text-secondary)' }}>
                        {formatNumber(d.project_count)}事業 · {formatYen(d.total_amount)}
                      </span>
                    </div>
                    <div className="h-2.5 rounded-full overflow-hidden" style={{ backgroundColor: 'var(--bg-canvas)' }}>
                      <div
                        className="h-full rounded-full"
                        style={{
                          width: `${Math.max(3, (d.project_count / maxDepthProj) * 100)}%`,
                          backgroundColor: d.depth >= 3 ? 'var(--note-rose)' : 'var(--accent-fund)',
                        }}
                      />
                    </div>
                  </div>
                ))}
              </div>
            )}

            {data.deepest_subcontract_projects.length > 0 && (
              <div className="pt-2 space-y-1.5">
                <div className="text-[11px] font-semibold" style={{ color: 'var(--text-secondary)' }}>
                  最深再委託事業（クリックで Money Call Graph を開く）
                </div>
                {data.deepest_subcontract_projects.slice(0, 6).map((p) => (
                  <button
                    key={`${p.fiscal_year}:${p.project_id}`}
                    type="button"
                    onClick={(e) =>
                      onNavigate(
                        {
                          kind: 'project',
                          id: p.project_id,
                          title: p.project_name,
                          fiscalYear: p.fiscal_year,
                          subMode: 'graph',
                        },
                        e.metaKey || e.ctrlKey
                      )
                    }
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer flex items-center justify-between gap-2 text-xs"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="min-w-0">
                      <div className="font-semibold truncate">{p.project_name}</div>
                      <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                        {p.ministry} · {p.block_count}ブロック · {formatYen(p.total_budget)}
                      </div>
                    </div>
                    <span
                      className="font-mono-ide text-[11px] font-bold px-2 py-0.5 rounded shrink-0"
                      style={{ backgroundColor: 'var(--note-rose-bg)', color: 'var(--note-rose)' }}
                    >
                      {p.max_depth}階層
                    </span>
                  </button>
                ))}
              </div>
            )}
          </section>

          {/* Speech Trends + Diagnostic Breakdown */}
          <div className="space-y-4">
            <section
              className="rounded-xl border p-4 space-y-3"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-xs font-bold flex items-center gap-1.5">
                  <Landmark className="w-3.5 h-3.5" style={{ color: 'var(--accent-diet)' }} />
                  月別 国会発言数トレンド
                </h2>
                {hoveredMonth && (
                  <span className="font-mono-ide text-[11px]" style={{ color: 'var(--accent-diet)' }}>
                    {hoveredMonth.month}: {formatNumber(hoveredMonth.speech_count)}発言 ({hoveredMonth.meeting_count}会議)
                  </span>
                )}
              </div>

              {data.speech_trends_by_month.length === 0 ? (
                <div className="py-8 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                  国会発言の月別データがありません
                </div>
              ) : (
                <svg viewBox="0 0 540 165" className="w-full h-auto block select-none">
                  {data.speech_trends_by_month.map((m, idx) => {
                    const count = data.speech_trends_by_month.length;
                    const plotW = 500;
                    const plotH = 120;
                    const slotW = plotW / Math.max(1, count);
                    const barW = Math.max(4, Math.min(28, slotW - 4));
                    const x = 24 + idx * slotW + (slotW - barW) / 2;
                    const h = Math.max(2, (m.speech_count / maxMonthSpeeches) * plotH);
                    const y = 14 + plotH - h;
                    const isHov = hoveredMonth?.month === m.month;
                    return (
                      <g
                        key={m.month}
                        onMouseEnter={() => setHoveredMonth(m)}
                        onMouseLeave={() => setHoveredMonth(null)}
                        className="cursor-pointer"
                      >
                        <rect
                          x={x}
                          y={y}
                          width={barW}
                          height={h}
                          rx={2}
                          fill={isHov ? 'var(--accent-primary)' : 'var(--accent-diet)'}
                          opacity={isHov ? 1 : 0.82}
                        />
                        {(count <= 12 || idx % Math.ceil(count / 8) === 0) && (
                          <text
                            x={x + barW / 2}
                            y={152}
                            textAnchor="middle"
                            fontSize={9}
                            fill="var(--text-muted)"
                            className="font-mono-ide"
                          >
                            {m.month.slice(2)}
                          </text>
                        )}
                      </g>
                    );
                  })}
                </svg>
              )}
            </section>

            {/* Linter Diagnostic Breakdown */}
            <section
              className="rounded-xl border p-4 space-y-2.5"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <h2 className="text-xs font-bold flex items-center gap-1.5">
                <AlertTriangle className="w-3.5 h-3.5" style={{ color: 'var(--note-amber)' }} />
                健全性 Linter ルール別内訳（クリックで問題パネルへ）
              </h2>
              <div className="space-y-1.5">
                {data.diagnostic_breakdown.map((d) => (
                  <button
                    key={d.rule_code}
                    type="button"
                    onClick={() => onOpenRuleInProblems(d.rule_code)}
                    className="w-full text-left p-2 rounded-lg border hover:bg-white/5 cursor-pointer flex items-center justify-between gap-2 text-xs"
                    style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
                  >
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="font-mono-ide text-[10.5px] font-semibold" style={{ color: 'var(--accent-primary)' }}>
                        {d.rule_code}
                      </span>
                      <span className="truncate" style={{ color: 'var(--text-secondary)' }}>
                        {d.rule_label || getRuleLabel(d.rule_code)}
                      </span>
                    </div>
                    <div className="flex items-center gap-1.5 font-mono-ide text-[10.5px] shrink-0">
                      {d.error_count > 0 && (
                        <span className="px-1.5 rounded" style={{ backgroundColor: 'var(--note-rose-bg)', color: 'var(--note-rose)' }}>
                          {d.error_count} err
                        </span>
                      )}
                      {d.warning_count > 0 && (
                        <span className="px-1.5 rounded" style={{ backgroundColor: 'var(--note-amber-bg)', color: 'var(--note-amber)' }}>
                          {d.warning_count} warn
                        </span>
                      )}
                      <span className="font-bold">{formatNumber(d.total)}</span>
                    </div>
                  </button>
                ))}
              </div>
            </section>
          </div>
        </div>
      </div>
    </div>
  );
}
