import { useEffect, useMemo, useState } from 'react';
import {
  AlertTriangle,
  Building2,
  FileText,
  GitCompare,
  Loader2,
  Network,
  Scale,
  Search,
  StickyNote,
  Tag,
} from 'lucide-react';
import { api } from '../../api/client';
import type {
  NavTarget,
  ProjectDetailResponse,
  ProjectSubMode,
} from '../../types/api';
import {
  formatNumber,
  formatRate,
  formatYen,
  getExecutionRateColor,
  getSeverityStyle,
} from '../../utils/format';
import { MoneyCallGraph } from './MoneyCallGraph';
import { ProjectDiffView } from './ProjectDiffView';

interface RsProjectViewerProps {
  projectId: string;
  fiscalYear: number | null;
  subMode: ProjectSubMode;
  highlightBlockId?: string | null;
  onChangeSubMode: (mode: ProjectSubMode) => void;
  onChangeFiscalYear: (fy: number) => void;
  onLoadedDetail?: (detail: ProjectDetailResponse) => void;
  onQuickAddNote: (quoteText: string, anchorLine: number) => void;
  onSearchTerm: (q: string) => void;
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

export function RsProjectViewer({
  projectId,
  fiscalYear,
  subMode,
  highlightBlockId,
  onChangeSubMode,
  onChangeFiscalYear,
  onLoadedDetail,
  onQuickAddNote,
  onSearchTerm,
  onNavigate,
}: RsProjectViewerProps) {
  const [detail, setDetail] = useState<ProjectDetailResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [expFilter, setExpFilter] = useState('');
  const [onlySingleBidExp, setOnlySingleBidExp] = useState(false);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getProjectDetail(projectId, fiscalYear, controller.signal)
      .then((res) => {
        setDetail(res);
        onLoadedDetail?.(res);
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') {
          setError(err?.message || '行政事業データの取得に失敗しました');
        }
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [projectId, fiscalYear]);

  const filteredExpenditures = useMemo(() => {
    if (!detail) return [];
    const q = expFilter.trim().toLowerCase();
    return detail.expenditures.filter((ex) => {
      if (onlySingleBidExp && !ex.is_single_bid) return false;
      if (!q) return true;
      return (
        ex.recipient_name.toLowerCase().includes(q) ||
        ex.corporate_number.includes(q) ||
        ex.block_name.toLowerCase().includes(q) ||
        ex.contract_method.toLowerCase().includes(q) ||
        ex.expense_category.toLowerCase().includes(q)
      );
    });
  }, [detail, expFilter, onlySingleBidExp]);

  if (loading && !detail) {
    return (
      <div className="flex-1 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>行政事業レビュー詳細を読み込み中…</span>
      </div>
    );
  }

  if (error || !detail) {
    return (
      <div className="flex-1 flex flex-col items-center justify-center p-8 text-center space-y-2">
        <div className="text-sm font-semibold" style={{ color: 'var(--note-rose)' }}>
          行政事業を読み込めませんでした
        </div>
        <div className="text-xs" style={{ color: 'var(--text-muted)' }}>
          {error || `事業 ID: ${projectId}`}
        </div>
      </div>
    );
  }

  const p = detail.project;
  const execPct = p.execution_rate ?? (p.total_budget > 0 ? (p.execution_amount / p.total_budget) * 100 : null);
  const sbRatio = detail.expenditure_summary.single_bid_ratio;

  return (
    <div className="flex flex-col flex-1 min-h-0 h-full overflow-hidden">
      {/* Sticky IDE Project Header */}
      <div
        className="px-4 py-3 border-b space-y-2.5 shrink-0"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        {/* Breadcrumb & Fiscal Year Pills */}
        <div className="flex items-center justify-between gap-2 flex-wrap">
          <div className="flex items-center gap-1.5 text-[11px] min-w-0 flex-wrap" style={{ color: 'var(--text-muted)' }}>
            <span className="font-semibold" style={{ color: 'var(--accent-primary)' }}>
              {p.ministry}
            </span>
            {p.bureau && (
              <>
                <span>/</span>
                <span>{p.bureau}</span>
              </>
            )}
            {p.division && (
              <>
                <span>/</span>
                <span>{p.division}</span>
              </>
            )}
            <span className="font-mono-ide ml-1 px-1.5 py-0.2 rounded border" style={{ borderColor: 'var(--border-subtle)', backgroundColor: 'var(--bg-canvas)' }}>
              ID: {p.project_id}
            </span>
          </div>

          {/* Available Years Time-Travel Switcher */}
          <div className="flex items-center gap-1">
            {detail.available_years.map((y) => {
              const active = y.fiscal_year === p.fiscal_year;
              return (
                <button
                  key={y.fiscal_year}
                  type="button"
                  onClick={() => onChangeFiscalYear(y.fiscal_year)}
                  className="px-2 py-0.5 rounded border font-mono-ide text-[11px] font-semibold cursor-pointer transition-colors"
                  style={{
                    backgroundColor: active ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
                    borderColor: active ? 'var(--accent-ref-border)' : 'var(--border-default)',
                    color: active ? 'var(--accent-primary)' : 'var(--text-secondary)',
                  }}
                >
                  FY{y.fiscal_year}
                </button>
              );
            })}
          </div>
        </div>

        {/* Title & Badges */}
        <div className="flex items-start justify-between gap-3">
          <div className="space-y-1 min-w-0">
            <h1 className="text-base font-bold leading-snug" style={{ color: 'var(--text-primary)' }}>
              {p.project_name}
            </h1>
            <div className="flex items-center gap-1.5 flex-wrap text-[10.5px]">
              {p.is_fund && (
                <span
                  className="px-1.5 py-0.5 rounded font-semibold border"
                  style={{
                    backgroundColor: 'var(--accent-fund-bg)',
                    borderColor: 'var(--accent-fund-border)',
                    color: 'var(--accent-fund)',
                  }}
                >
                  基金事業
                </span>
              )}
              {p.account_category && (
                <span
                  className="px-1.5 py-0.5 rounded border"
                  style={{
                    backgroundColor: 'var(--bg-canvas)',
                    borderColor: 'var(--border-subtle)',
                    color: 'var(--text-secondary)',
                  }}
                >
                  {p.account_category}
                </span>
              )}
              {p.implementation_method && (
                <span
                  className="px-1.5 py-0.5 rounded border"
                  style={{
                    backgroundColor: 'var(--bg-canvas)',
                    borderColor: 'var(--border-subtle)',
                    color: 'var(--text-secondary)',
                  }}
                >
                  {p.implementation_method}
                </span>
              )}
              {(p.start_year || p.end_year) && (
                <span className="font-mono-ide" style={{ color: 'var(--text-muted)' }}>
                  実施期間: {p.start_year || '?'}年度〜{p.end_year ? `${p.end_year}年度` : '終了予定なし'}
                </span>
              )}
            </div>
          </div>

          {/* Sub-mode tabs */}
          <div
            className="flex items-center p-0.5 rounded-lg border shrink-0"
            style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-default)' }}
          >
            {(
              [
                ['overview', '概要・支出', FileText],
                ['graph', '資金フロー', Network],
                ['diff', '年度比較 Diff', GitCompare],
              ] as const
            ).map(([id, label, Icon]) => {
              const active = subMode === id;
              return (
                <button
                  key={id}
                  type="button"
                  onClick={() => onChangeSubMode(id)}
                  className="h-7 px-2.5 rounded-md text-xs font-medium inline-flex items-center gap-1.5 cursor-pointer transition-colors"
                  style={{
                    backgroundColor: active ? 'var(--bg-active)' : 'transparent',
                    color: active ? 'var(--accent-primary)' : 'var(--text-secondary)',
                  }}
                >
                  <Icon className="w-3.5 h-3.5" />
                  <span>{label}</span>
                </button>
              );
            })}
          </div>
        </div>
      </div>

      {/* Sub-mode Body */}
      {subMode === 'graph' ? (
        <MoneyCallGraph
          projectId={p.project_id}
          fiscalYear={p.fiscal_year}
          highlightBlockId={highlightBlockId}
          onNavigate={onNavigate}
        />
      ) : subMode === 'diff' ? (
        <ProjectDiffView
          projectId={p.project_id}
          availableYears={detail.available_years.map((y) => y.fiscal_year)}
          onNavigate={onNavigate}
        />
      ) : (
        <div className="flex-1 overflow-y-auto p-4 space-y-5">
          {/* Inline Linter Diagnostics Banner */}
          {detail.diagnostics.length > 0 && (
            <div className="space-y-1.5">
              {detail.diagnostics.map((d) => {
                const st = getSeverityStyle(d.severity);
                return (
                  <div
                    key={d.id}
                    className="p-2.5 rounded-lg border flex items-start justify-between gap-3 text-xs"
                    style={{
                      backgroundColor: st.bg,
                      borderColor: st.border,
                    }}
                  >
                    <div className="flex items-start gap-2 min-w-0">
                      <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" style={{ color: st.color }} />
                      <div className="space-y-0.5">
                        <div className="flex items-center gap-1.5 flex-wrap">
                          <span className="font-mono-ide text-[10.5px] font-bold" style={{ color: st.color }}>
                            {d.rule_code}
                          </span>
                          <span className="font-semibold" style={{ color: 'var(--text-primary)' }}>
                            {d.title}
                          </span>
                        </div>
                        {d.detail && (
                          <div className="text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                            {d.detail}
                          </div>
                        )}
                      </div>
                    </div>
                    {d.rule_code === 'DEEP_SUBCONTRACT' && (
                      <button
                        type="button"
                        onClick={() => onChangeSubMode('graph')}
                        className="shrink-0 px-2 py-1 rounded border text-[10.5px] font-semibold cursor-pointer"
                        style={{
                          backgroundColor: 'var(--bg-elevated)',
                          borderColor: st.border,
                          color: st.color,
                        }}
                      >
                        Call Graph で確認 →
                      </button>
                    )}
                  </div>
                );
              })}
            </div>
          )}

          {/* Budget / Execution / Carryover Cards */}
          <div className="grid grid-cols-2 lg:grid-cols-4 gap-3">
            <div
              className="p-3 rounded-lg border space-y-1"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                歳出予算現額（計）
              </div>
              <div className="text-lg font-bold font-mono-ide" style={{ color: 'var(--accent-budget)' }}>
                {formatYen(p.total_budget)}
              </div>
              <div className="text-[10px] font-mono-ide space-x-2" style={{ color: 'var(--text-muted)' }}>
                <span>当初 {formatYen(p.initial_budget)}</span>
                {p.supplementary_budget > 0 && <span>補正 {formatYen(p.supplementary_budget)}</span>}
              </div>
            </div>

            <div
              className="p-3 rounded-lg border space-y-1.5"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="flex items-center justify-between text-[10.5px]">
                <span style={{ color: 'var(--text-muted)' }}>執行額・執行率</span>
                <span
                  className="font-mono-ide font-bold"
                  style={{ color: getExecutionRateColor(execPct) }}
                >
                  {formatRate(execPct)}
                </span>
              </div>
              <div className="text-lg font-bold font-mono-ide" style={{ color: 'var(--text-primary)' }}>
                {formatYen(p.execution_amount)}
              </div>
              <div className="h-1.5 rounded-full overflow-hidden" style={{ backgroundColor: 'var(--bg-hover)' }}>
                <div
                  className="h-full rounded-full"
                  style={{
                    width: `${Math.min(100, Math.max(0, execPct ?? 0))}%`,
                    backgroundColor: getExecutionRateColor(execPct),
                  }}
                />
              </div>
            </div>

            <div
              className="p-3 rounded-lg border space-y-1"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                前年度繰越 / 翌年度要求
              </div>
              <div className="text-sm font-bold font-mono-ide" style={{ color: 'var(--text-primary)' }}>
                繰越: {formatYen(p.carryover)}
              </div>
              <div className="text-xs font-mono-ide" style={{ color: 'var(--accent-primary)' }}>
                翌年度要求: {formatYen(p.next_year_request)}
              </div>
            </div>

            <div
              className="p-3 rounded-lg border space-y-1"
              style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
            >
              <div className="text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                支出構造（ブロック・再委託）
              </div>
              <div className="text-sm font-bold font-mono-ide" style={{ color: 'var(--text-primary)' }}>
                {formatNumber(detail.expenditure_summary.recipient_count)}社 /{' '}
                {detail.expenditure_summary.block_count}ブロック
              </div>
              <div className="text-[10.5px] font-mono-ide flex items-center justify-between">
                <span
                  style={{
                    color: (sbRatio ?? 0) >= 0.5 ? 'var(--note-rose)' : 'var(--text-secondary)',
                  }}
                >
                  一者/随契 {sbRatio !== null ? `${Math.round(sbRatio * 100)}%` : '—'}
                </span>
                <span style={{ color: 'var(--accent-fund)' }}>
                  深度 {detail.expenditure_summary.max_subcontract_depth}
                </span>
              </div>
            </div>
          </div>

          {/* Summary / Purpose / Current Issue */}
          <div className="grid grid-cols-1 xl:grid-cols-2 gap-3">
            {[
              { title: '事業概要', text: p.summary, line: 1 },
              { title: '事業の目的', text: p.purpose, line: 2 },
              ...(p.current_issue ? [{ title: '現状・課題', text: p.current_issue, line: 3 }] : []),
            ].map((sec) => (
              <div
                key={sec.title}
                className="p-3.5 rounded-lg border space-y-1.5"
                style={{
                  backgroundColor: 'var(--bg-surface)',
                  borderColor: 'var(--border-default)',
                }}
              >
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold" style={{ color: 'var(--accent-primary)' }}>
                    {sec.title}
                  </span>
                  {sec.text && (
                    <button
                      type="button"
                      onClick={() => onQuickAddNote(sec.text.slice(0, 140), sec.line)}
                      className="text-[10.5px] inline-flex items-center gap-1 px-1.5 py-0.5 rounded hover:bg-white/10 cursor-pointer"
                      style={{ color: 'var(--note-amber)' }}
                    >
                      <StickyNote className="w-3 h-3" />
                      メモを追加
                    </button>
                  )}
                </div>
                <p className="text-[13px] kokkai-prose whitespace-pre-wrap m-0" style={{ color: 'var(--text-primary)' }}>
                  {sec.text || '（記載なし）'}
                </p>
              </div>
            ))}
          </div>

          {/* Related Laws & Policy Tags */}
          {(p.related_laws.length > 0 || p.policy_tags.length > 0) && (
            <div className="flex items-center gap-2 flex-wrap">
              {p.related_laws.map((law) => (
                <button
                  key={law}
                  type="button"
                  onClick={() => onSearchTerm(law)}
                  title="この根拠法令を横断検索"
                  className="inline-flex items-center gap-1 px-2 py-1 rounded-md border text-[11px] cursor-pointer hover:opacity-90"
                  style={{
                    backgroundColor: 'var(--accent-diet-bg)',
                    borderColor: 'var(--accent-diet-border)',
                    color: 'var(--accent-diet)',
                  }}
                >
                  <Scale className="w-3 h-3" />
                  <span>{law}</span>
                </button>
              ))}
              {p.policy_tags.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  onClick={() => onSearchTerm(tag)}
                  className="inline-flex items-center gap-1 px-2 py-1 rounded-md border text-[11px] cursor-pointer hover:opacity-90"
                  style={{
                    backgroundColor: 'var(--bg-surface)',
                    borderColor: 'var(--border-default)',
                    color: 'var(--text-secondary)',
                  }}
                >
                  <Tag className="w-3 h-3" />
                  <span>{tag}</span>
                </button>
              ))}
            </div>
          )}

          {/* KPI Table */}
          <div
            className="rounded-lg border overflow-hidden"
            style={{ borderColor: 'var(--border-default)', backgroundColor: 'var(--bg-surface)' }}
          >
            <div
              className="px-3.5 py-2 border-b flex items-center justify-between"
              style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
            >
              <span className="text-xs font-semibold">成果目標・活動指標 (KPI)</span>
              <span className="font-mono-ide text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                {detail.kpis.length}指標
              </span>
            </div>
            {detail.kpis.length === 0 ? (
              <div className="p-4 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                登録された KPI 指標はありません
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-xs border-collapse">
                  <thead>
                    <tr
                      className="text-[10.5px] border-b"
                      style={{
                        backgroundColor: 'var(--bg-gutter)',
                        borderColor: 'var(--border-subtle)',
                        color: 'var(--text-muted)',
                      }}
                    >
                      <th className="text-left px-3 py-2 w-28">種別</th>
                      <th className="text-left px-3 py-2">指標名</th>
                      <th className="text-right px-3 py-2 w-24">目標値</th>
                      <th className="text-right px-3 py-2 w-24">実績値</th>
                      <th className="text-right px-3 py-2 w-28">達成率</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                    {detail.kpis.map((k) => (
                      <tr key={k.id} style={{ borderColor: 'var(--border-subtle)' }}>
                        <td className="px-3 py-2 align-top">
                          <span
                            className="inline-block px-1.5 py-0.5 rounded text-[10px]"
                            style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-secondary)' }}
                          >
                            {k.kpi_type || 'KPI'}
                          </span>
                        </td>
                        <td className="px-3 py-2 align-top">
                          <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                            {k.indicator_name}
                          </div>
                          {k.unit && (
                            <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                              単位: {k.unit}
                              {k.target_year ? ` · 目標年度 ${k.target_year}` : ''}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide align-top" style={{ color: 'var(--text-secondary)' }}>
                          {k.target_value || '—'}
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide font-semibold align-top" style={{ color: 'var(--text-primary)' }}>
                          {k.actual_value || '—'}
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide align-top">
                          <span
                            className="font-semibold"
                            style={{ color: getExecutionRateColor(k.achievement_rate) }}
                          >
                            {formatRate(k.achievement_rate)}
                          </span>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>

          {/* Expenditures Table */}
          <div
            className="rounded-lg border overflow-hidden"
            style={{ borderColor: 'var(--border-default)', backgroundColor: 'var(--bg-surface)' }}
          >
            <div
              className="px-3.5 py-2 border-b flex items-center justify-between gap-2 flex-wrap"
              style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
            >
              <div className="flex items-center gap-2">
                <span className="text-xs font-semibold">支出先・契約明細</span>
                <span className="font-mono-ide text-[10.5px]" style={{ color: 'var(--text-muted)' }}>
                  {filteredExpenditures.length} / {detail.expenditures.length}件
                </span>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setOnlySingleBidExp((v) => !v)}
                  className="h-6 px-2 rounded border text-[10.5px] cursor-pointer"
                  style={{
                    backgroundColor: onlySingleBidExp ? 'var(--note-rose-bg)' : 'var(--bg-canvas)',
                    borderColor: onlySingleBidExp ? 'var(--note-rose-border)' : 'var(--border-default)',
                    color: onlySingleBidExp ? 'var(--note-rose)' : 'var(--text-secondary)',
                  }}
                >
                  一者応札/随契のみ ({detail.expenditure_summary.single_bid_count})
                </button>
                <div className="relative w-48">
                  <Search
                    className="w-3 h-3 absolute left-2 top-1/2 -translate-y-1/2 pointer-events-none"
                    style={{ color: 'var(--text-muted)' }}
                  />
                  <input
                    type="text"
                    value={expFilter}
                    onChange={(e) => setExpFilter(e.target.value)}
                    placeholder="法人名・ブロックで絞込…"
                    className="w-full h-6 pl-6 pr-2 rounded border text-[11px] outline-none"
                    style={{
                      backgroundColor: 'var(--bg-input)',
                      borderColor: 'var(--border-default)',
                      color: 'var(--text-primary)',
                    }}
                  />
                </div>
              </div>
            </div>

            {filteredExpenditures.length === 0 ? (
              <div className="p-4 text-center text-xs" style={{ color: 'var(--text-muted)' }}>
                一致する支出先データはありません
              </div>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-xs border-collapse">
                  <thead>
                    <tr
                      className="text-[10.5px] border-b"
                      style={{
                        backgroundColor: 'var(--bg-gutter)',
                        borderColor: 'var(--border-subtle)',
                        color: 'var(--text-muted)',
                      }}
                    >
                      <th className="text-left px-3 py-2 w-24">ブロック</th>
                      <th className="text-left px-3 py-2">支出先名称（クリックで逆引き）</th>
                      <th className="text-left px-3 py-2 w-36">契約方式</th>
                      <th className="text-right px-3 py-2 w-16">応札</th>
                      <th className="text-right px-3 py-2 w-28">支出額</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
                    {filteredExpenditures.map((ex) => (
                      <tr key={ex.id} className="hover:bg-white/5" style={{ borderColor: 'var(--border-subtle)' }}>
                        <td className="px-3 py-2 align-top">
                          <span
                            className="font-mono-ide text-[10px] px-1.5 py-0.5 rounded font-semibold"
                            style={{ backgroundColor: 'var(--bg-hover)', color: 'var(--text-secondary)' }}
                          >
                            {ex.block_id || '—'}
                          </span>
                          {ex.block_name && (
                            <div className="text-[10px] mt-0.5 truncate max-w-[110px]" style={{ color: 'var(--text-muted)' }}>
                              {ex.block_name}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-2 align-top">
                          {ex.corporate_number ? (
                            <button
                              type="button"
                              onClick={(e) =>
                                onNavigate(
                                  {
                                    kind: 'recipient',
                                    id: ex.corporate_number,
                                    title: ex.recipient_name,
                                    fiscalYear: p.fiscal_year,
                                  },
                                  e.metaKey || e.ctrlKey
                                )
                              }
                              className="text-left group cursor-pointer"
                            >
                              <div className="inline-flex items-center gap-1.5 font-semibold group-hover:underline" style={{ color: 'var(--accent-recipient)' }}>
                                <Building2 className="w-3.5 h-3.5 shrink-0" />
                                <span>{ex.recipient_name}</span>
                              </div>
                              <div className="font-mono-ide text-[10px]" style={{ color: 'var(--text-muted)' }}>
                                {ex.corporate_number}
                                {ex.location ? ` · ${ex.location}` : ''}
                              </div>
                            </button>
                          ) : (
                            <div>
                              <div className="font-medium" style={{ color: 'var(--text-primary)' }}>
                                {ex.recipient_name || '（支出先記載なし）'}
                              </div>
                              {ex.expense_category && (
                                <div className="text-[10px]" style={{ color: 'var(--text-muted)' }}>
                                  {ex.expense_category}
                                </div>
                              )}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-2 align-top">
                          <span
                            className="inline-block text-[10.5px] px-1.5 py-0.5 rounded"
                            style={{
                              backgroundColor: ex.is_single_bid ? 'var(--note-rose-bg)' : 'var(--bg-canvas)',
                              color: ex.is_single_bid ? 'var(--note-rose)' : 'var(--text-secondary)',
                            }}
                          >
                            {ex.contract_method || '—'}
                          </span>
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide align-top" style={{ color: ex.bidder_count === 1 ? 'var(--note-rose)' : 'var(--text-secondary)' }}>
                          {ex.bidder_count !== null ? `${ex.bidder_count}社` : '—'}
                        </td>
                        <td className="px-3 py-2 text-right font-mono-ide font-semibold align-top" style={{ color: 'var(--accent-budget)' }}>
                          {formatYen(ex.amount)}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
