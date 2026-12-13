import { useEffect, useState } from 'react';
import { ArrowRight, Building2, GitCompare, Loader2 } from 'lucide-react';
import { api } from '../../api/client';
import type { NavTarget, ProjectDiffResponse, TextDiffField } from '../../types/api';
import { formatDeltaYen, formatYen } from '../../utils/format';

interface ProjectDiffViewProps {
  projectId: string;
  availableYears: number[];
  onNavigate: (target: NavTarget, toSide?: boolean) => void;
}

function TextDiffPanel({
  label,
  field,
  styleMode,
}: {
  label: string;
  field: TextDiffField;
  styleMode: 'split' | 'unified';
}) {
  if (!field.changed && !field.from && !field.to) return null;

  return (
    <div
      className="rounded-lg border overflow-hidden"
      style={{ borderColor: 'var(--border-default)', backgroundColor: 'var(--bg-surface)' }}
    >
      <div
        className="px-3 py-1.5 border-b flex items-center justify-between text-xs"
        style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
      >
        <span className="font-semibold">{label}</span>
        <span
          className="font-mono-ide text-[10px] px-1.5 py-0.5 rounded"
          style={{
            backgroundColor: field.changed ? 'var(--note-amber-bg)' : 'var(--bg-hover)',
            color: field.changed ? 'var(--note-amber)' : 'var(--text-muted)',
          }}
        >
          {field.changed ? '変更あり' : '変更なし'}
        </span>
      </div>

      {styleMode === 'unified' ? (
        <div className="p-3 text-xs kokkai-prose whitespace-pre-wrap">
          {field.hunks.length > 0 ? (
            field.hunks.map((h, i) => (
              <span
                key={i}
                className={
                  h.op === 'delete'
                    ? 'diff-seg-del'
                    : h.op === 'insert'
                      ? 'diff-seg-add'
                      : ''
                }
                style={{
                  color:
                    h.op === 'delete'
                      ? 'var(--diff-del-text)'
                      : h.op === 'insert'
                        ? 'var(--diff-add-text)'
                        : 'var(--text-primary)',
                }}
              >
                {h.text}
              </span>
            ))
          ) : (
            <span style={{ color: 'var(--text-secondary)' }}>{field.to || field.from || '—'}</span>
          )}
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 divide-y md:divide-y-0 md:divide-x" style={{ borderColor: 'var(--border-subtle)' }}>
          <div className="p-3 text-xs kokkai-prose whitespace-pre-wrap" style={{ backgroundColor: field.changed ? 'var(--diff-del-bg)' : 'transparent' }}>
            {field.hunks.length > 0
              ? field.hunks
                  .filter((h) => h.op !== 'insert')
                  .map((h, i) => (
                    <span key={i} className={h.op === 'delete' ? 'diff-seg-del' : ''}>
                      {h.text}
                    </span>
                  ))
              : field.from || '—'}
          </div>
          <div className="p-3 text-xs kokkai-prose whitespace-pre-wrap" style={{ backgroundColor: field.changed ? 'var(--diff-add-bg)' : 'transparent' }}>
            {field.hunks.length > 0
              ? field.hunks
                  .filter((h) => h.op !== 'delete')
                  .map((h, i) => (
                    <span key={i} className={h.op === 'insert' ? 'diff-seg-add' : ''}>
                      {h.text}
                    </span>
                  ))
              : field.to || '—'}
          </div>
        </div>
      )}
    </div>
  );
}

export function ProjectDiffView({
  projectId,
  availableYears,
  onNavigate,
}: ProjectDiffViewProps) {
  const sortedYears = [...availableYears].sort((a, b) => b - a);
  const [toYear, setToYear] = useState<number | null>(sortedYears[0] ?? null);
  const [fromYear, setFromYear] = useState<number | null>(sortedYears[1] ?? sortedYears[0] ?? null);
  const [diffStyle, setDiffStyle] = useState<'split' | 'unified'>('split');

  const [diff, setDiff] = useState<ProjectDiffResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    const controller = new AbortController();
    setLoading(true);
    setError(null);
    api
      .getProjectDiff(
        projectId,
        {
          from_year: fromYear ?? undefined,
          to_year: toYear ?? undefined,
        },
        controller.signal
      )
      .then((res) => {
        setDiff(res);
        if (fromYear === null && res.from_year) setFromYear(res.from_year);
        if (toYear === null && res.to_year) setToYear(res.to_year);
      })
      .catch((err) => {
        if (err?.name !== 'AbortError') setError(err?.message || '年度比較データの取得に失敗しました');
      })
      .finally(() => setLoading(false));

    return () => controller.abort();
  }, [projectId, fromYear, toYear]);

  if (loading && !diff) {
    return (
      <div className="py-16 flex items-center justify-center gap-2 text-xs" style={{ color: 'var(--text-muted)' }}>
        <Loader2 className="w-4 h-4 animate-spin" />
        <span>年度間 Diff を計算中…</span>
      </div>
    );
  }

  if (error || !diff) {
    return (
      <div className="p-8 text-center text-xs" style={{ color: 'var(--note-rose)' }}>
        {error || '比較可能な年度データがありません'}
      </div>
    );
  }

  const years = diff.available_years.length > 0 ? diff.available_years : sortedYears;

  const budgetRows: Array<{ label: string; entry: ProjectDiffResponse['budget_diff']['total_budget'] }> = [
    { label: '当初予算', entry: diff.budget_diff.initial_budget },
    { label: '補正予算', entry: diff.budget_diff.supplementary_budget },
    { label: '前年度からの繰越', entry: diff.budget_diff.carryover },
    { label: '歳出予算現額（計）', entry: diff.budget_diff.total_budget },
    { label: '執行額', entry: diff.budget_diff.execution_amount },
    { label: '翌年度要求額', entry: diff.budget_diff.next_year_request },
  ];

  return (
    <div className="p-4 space-y-5 overflow-y-auto flex-1 min-h-0">
      {/* Year Selector Bar */}
      <div
        className="p-3 rounded-lg border flex items-center justify-between gap-3 flex-wrap"
        style={{ backgroundColor: 'var(--bg-surface)', borderColor: 'var(--border-default)' }}
      >
        <div className="flex items-center gap-2 text-xs">
          <GitCompare className="w-4 h-4" style={{ color: 'var(--accent-primary)' }} />
          <span className="font-semibold">年度間タイムトラベル比較:</span>
          <select
            value={fromYear ?? diff.from_year}
            onChange={(e) => setFromYear(Number(e.target.value))}
            className="h-7 px-2 rounded border font-mono-ide text-xs outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            {years.map((y) => (
              <option key={y} value={y}>
                FY{y}
              </option>
            ))}
          </select>
          <ArrowRight className="w-3.5 h-3.5" style={{ color: 'var(--text-muted)' }} />
          <select
            value={toYear ?? diff.to_year}
            onChange={(e) => setToYear(Number(e.target.value))}
            className="h-7 px-2 rounded border font-mono-ide text-xs outline-none cursor-pointer"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-default)',
              color: 'var(--text-primary)',
            }}
          >
            {years.map((y) => (
              <option key={y} value={y}>
                FY{y}
              </option>
            ))}
          </select>
        </div>

        <div className="flex items-center gap-1 text-xs">
          <button
            type="button"
            onClick={() => setDiffStyle('split')}
            className="px-2.5 py-1 rounded border text-[11px] cursor-pointer"
            style={{
              backgroundColor: diffStyle === 'split' ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
              borderColor: diffStyle === 'split' ? 'var(--accent-ref-border)' : 'var(--border-default)',
              color: diffStyle === 'split' ? 'var(--accent-primary)' : 'var(--text-secondary)',
            }}
          >
            左右並置 (Split)
          </button>
          <button
            type="button"
            onClick={() => setDiffStyle('unified')}
            className="px-2.5 py-1 rounded border text-[11px] cursor-pointer"
            style={{
              backgroundColor: diffStyle === 'unified' ? 'var(--accent-ref-bg)' : 'var(--bg-canvas)',
              borderColor: diffStyle === 'unified' ? 'var(--accent-ref-border)' : 'var(--border-default)',
              color: diffStyle === 'unified' ? 'var(--accent-primary)' : 'var(--text-secondary)',
            }}
          >
            インライン (Unified)
          </button>
        </div>
      </div>

      {years.length <= 1 && (
        <div
          className="p-3 rounded-lg border text-xs"
          style={{
            backgroundColor: 'var(--note-amber-bg)',
            borderColor: 'var(--note-amber-border)',
            color: 'var(--note-amber)',
          }}
        >
          この事業はデータベース内に単一年度（FY{diff.to_year}）のみ収録されているため、同一年度比較を表示しています。
        </div>
      )}

      {/* Budget Diff Table */}
      <div
        className="rounded-lg border overflow-hidden"
        style={{ borderColor: 'var(--border-default)', backgroundColor: 'var(--bg-surface)' }}
      >
        <div
          className="px-3 py-2 border-b text-xs font-semibold"
          style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
        >
          予算・執行額の推移 (FY{diff.from_year} → FY{diff.to_year})
        </div>
        <div className="overflow-x-auto">
          <table className="w-full text-xs border-collapse font-mono-ide">
            <thead>
              <tr style={{ backgroundColor: 'var(--bg-gutter)', color: 'var(--text-muted)' }}>
                <th className="text-left px-3 py-2 font-sans font-semibold">項目</th>
                <th className="text-right px-3 py-2">FY{diff.from_year}</th>
                <th className="text-right px-3 py-2">FY{diff.to_year}</th>
                <th className="text-right px-3 py-2">増減額</th>
                <th className="text-right px-3 py-2">増減率</th>
              </tr>
            </thead>
            <tbody className="divide-y" style={{ borderColor: 'var(--border-subtle)' }}>
              {budgetRows.map((row) => {
                const pos = row.entry.delta > 0;
                const neg = row.entry.delta < 0;
                return (
                  <tr key={row.label} style={{ borderColor: 'var(--border-subtle)' }}>
                    <td className="px-3 py-2 font-sans font-medium" style={{ color: 'var(--text-primary)' }}>
                      {row.label}
                    </td>
                    <td className="px-3 py-2 text-right" style={{ color: 'var(--text-secondary)' }}>
                      {formatYen(row.entry.from)}
                    </td>
                    <td className="px-3 py-2 text-right font-semibold" style={{ color: 'var(--text-primary)' }}>
                      {formatYen(row.entry.to)}
                    </td>
                    <td
                      className="px-3 py-2 text-right font-semibold"
                      style={{
                        color: pos
                          ? 'var(--diff-add-text)'
                          : neg
                            ? 'var(--diff-del-text)'
                            : 'var(--text-muted)',
                      }}
                    >
                      {formatDeltaYen(row.entry.delta)}
                    </td>
                    <td
                      className="px-3 py-2 text-right"
                      style={{
                        color: pos
                          ? 'var(--diff-add-text)'
                          : neg
                            ? 'var(--diff-del-text)'
                            : 'var(--text-muted)',
                      }}
                    >
                      {row.entry.delta_pct !== null
                        ? `${row.entry.delta_pct > 0 ? '+' : ''}${row.entry.delta_pct.toFixed(1)}%`
                        : '—'}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>

      {/* Text Diffs */}
      <div className="space-y-3">
        <TextDiffPanel label="事業名" field={diff.text_diffs.project_name} styleMode={diffStyle} />
        <TextDiffPanel label="事業概要" field={diff.text_diffs.summary} styleMode={diffStyle} />
        <TextDiffPanel label="事業の目的" field={diff.text_diffs.purpose} styleMode={diffStyle} />
        <TextDiffPanel label="現状・課題" field={diff.text_diffs.current_issue} styleMode={diffStyle} />
      </div>

      {/* KPI Diffs */}
      {(diff.kpi_diffs.modified.length > 0 ||
        diff.kpi_diffs.added.length > 0 ||
        diff.kpi_diffs.removed.length > 0) && (
        <div
          className="rounded-lg border overflow-hidden"
          style={{ borderColor: 'var(--border-default)', backgroundColor: 'var(--bg-surface)' }}
        >
          <div
            className="px-3 py-2 border-b text-xs font-semibold"
            style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
          >
            成果目標 (KPI) の変化（追加 {diff.kpi_diffs.added.length} / 削除 {diff.kpi_diffs.removed.length} / 変更 {diff.kpi_diffs.modified.length}）
          </div>
          <div className="p-3 space-y-2 text-xs">
            {diff.kpi_diffs.added.map((k, idx) => (
              <div
                key={`add-${idx}`}
                className="p-2 rounded border flex items-center justify-between gap-3 flex-wrap"
                style={{ backgroundColor: 'var(--diff-add-bg)', borderColor: 'var(--border-subtle)' }}
              >
                <span className="font-semibold">
                  <span className="font-mono-ide mr-1.5" style={{ color: 'var(--diff-add-text)' }}>+</span>
                  {String(k.indicator_name || '新規指標')}
                </span>
                <span className="font-mono-ide text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  目標: {String(k.target_value || '—')} · 実績: {String(k.actual_value || '—')}
                </span>
              </div>
            ))}
            {diff.kpi_diffs.removed.map((k, idx) => (
              <div
                key={`rem-${idx}`}
                className="p-2 rounded border flex items-center justify-between gap-3 flex-wrap"
                style={{ backgroundColor: 'var(--diff-del-bg)', borderColor: 'var(--border-subtle)' }}
              >
                <span className="font-semibold">
                  <span className="font-mono-ide mr-1.5" style={{ color: 'var(--diff-del-text)' }}>-</span>
                  {String(k.indicator_name || '削除指標')}
                </span>
                <span className="font-mono-ide text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  目標: {String(k.target_value || '—')} · 実績: {String(k.actual_value || '—')}
                </span>
              </div>
            ))}
            {diff.kpi_diffs.modified.map((k, idx) => (
              <div
                key={`mod-${idx}`}
                className="p-2 rounded border flex items-center justify-between gap-3 flex-wrap"
                style={{ backgroundColor: 'var(--bg-canvas)', borderColor: 'var(--border-subtle)' }}
              >
                <span className="font-semibold">{k.indicator_name}</span>
                <span className="font-mono-ide text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  目標: {k.from_target || '—'} → {k.to_target || '—'} · 実績: {k.from_actual || '—'} → {k.to_actual || '—'}
                </span>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* Recipient Diffs */}
      {(diff.recipient_diffs.changed.length > 0 ||
        diff.recipient_diffs.added.length > 0 ||
        diff.recipient_diffs.removed.length > 0) && (
        <div
          className="rounded-lg border overflow-hidden"
          style={{ borderColor: 'var(--border-default)', backgroundColor: 'var(--bg-surface)' }}
        >
          <div
            className="px-3 py-2 border-b text-xs font-semibold"
            style={{ backgroundColor: 'var(--bg-elevated)', borderColor: 'var(--border-subtle)' }}
          >
            主な支出先法人の変動 (追加 {diff.recipient_diffs.added.length} / 減少・離脱 {diff.recipient_diffs.removed.length} / 継続変動 {diff.recipient_diffs.changed.length})
          </div>
          <div className="divide-y text-xs" style={{ borderColor: 'var(--border-subtle)' }}>
            {diff.recipient_diffs.added.map((r, idx) => (
              <div
                key={`add-${idx}`}
                className="px-3 py-2 flex items-center justify-between gap-2"
                style={{ backgroundColor: 'var(--diff-add-bg)' }}
              >
                <button
                  type="button"
                  disabled={!r.corporate_number}
                  onClick={(e) =>
                    r.corporate_number &&
                    onNavigate(
                      { kind: 'recipient', id: r.corporate_number, title: r.recipient_name },
                      e.metaKey || e.ctrlKey
                    )
                  }
                  className="inline-flex items-center gap-1.5 font-medium hover:underline cursor-pointer disabled:cursor-default text-left"
                >
                  <span className="font-mono-ide font-bold" style={{ color: 'var(--diff-add-text)' }}>
                    +
                  </span>
                  <Building2 className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-recipient)' }} />
                  <span>{r.recipient_name}</span>
                </button>
                <span className="font-mono-ide font-semibold" style={{ color: 'var(--diff-add-text)' }}>
                  +{formatYen(r.amount)}
                </span>
              </div>
            ))}
            {diff.recipient_diffs.removed.map((r, idx) => (
              <div
                key={`rem-${idx}`}
                className="px-3 py-2 flex items-center justify-between gap-2"
                style={{ backgroundColor: 'var(--diff-del-bg)' }}
              >
                <button
                  type="button"
                  disabled={!r.corporate_number}
                  onClick={(e) =>
                    r.corporate_number &&
                    onNavigate(
                      { kind: 'recipient', id: r.corporate_number, title: r.recipient_name },
                      e.metaKey || e.ctrlKey
                    )
                  }
                  className="inline-flex items-center gap-1.5 font-medium hover:underline cursor-pointer disabled:cursor-default text-left"
                >
                  <span className="font-mono-ide font-bold" style={{ color: 'var(--diff-del-text)' }}>
                    -
                  </span>
                  <Building2 className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-recipient)' }} />
                  <span>{r.recipient_name}</span>
                </button>
                <span className="font-mono-ide font-semibold" style={{ color: 'var(--diff-del-text)' }}>
                  -{formatYen(r.amount)}
                </span>
              </div>
            ))}
            {diff.recipient_diffs.changed.map((r, idx) => (
              <div
                key={`chg-${idx}`}
                className="px-3 py-2 flex items-center justify-between gap-2"
              >
                <button
                  type="button"
                  disabled={!r.corporate_number}
                  onClick={(e) =>
                    r.corporate_number &&
                    onNavigate(
                      { kind: 'recipient', id: r.corporate_number, title: r.recipient_name },
                      e.metaKey || e.ctrlKey
                    )
                  }
                  className="inline-flex items-center gap-1.5 font-medium hover:underline cursor-pointer disabled:cursor-default text-left"
                >
                  <Building2 className="w-3.5 h-3.5 shrink-0" style={{ color: 'var(--accent-recipient)' }} />
                  <span>{r.recipient_name}</span>
                </button>
                <span className="font-mono-ide text-[11px]" style={{ color: 'var(--text-secondary)' }}>
                  {formatYen(r.from_amount)} → {formatYen(r.to_amount)} ({formatDeltaYen(r.delta)})
                </span>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
