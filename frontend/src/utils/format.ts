export function formatNumber(n: number | null | undefined): string {
  if (n === null || n === undefined || Number.isNaN(n)) return '—';
  return n.toLocaleString('ja-JP');
}

export function formatCompactCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 10_000) return `${Math.round(n / 1_000)}k`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}k`;
  return String(n);
}

/**
 * Format an amount in JPY (円) into readable Japanese units (兆円 / 億円 / 万円 / 円).
 * Note: RS / MOF API amounts — inspect API_CONTRACT.md to confirm whether unit is 円 or 百万円!
 */
export function formatYen(amountYen: number | null | undefined): string {
  if (amountYen === null || amountYen === undefined || Number.isNaN(amountYen)) return '—';
  const sign = amountYen < 0 ? '-' : '';
  const abs = Math.abs(amountYen);
  if (abs === 0) return '0円';
  if (abs >= 1_000_000_000_000) {
    return `${sign}${(abs / 1_000_000_000_000).toFixed(2)}兆円`;
  }
  if (abs >= 100_000_000) {
    const oku = abs / 100_000_000;
    return `${sign}${oku >= 100 ? Math.round(oku).toLocaleString('ja-JP') : oku.toFixed(1)}億円`;
  }
  if (abs >= 1_000_000) {
    return `${sign}${Math.round(abs / 1_000_000).toLocaleString('ja-JP')}百万円`;
  }
  if (abs >= 10_000) {
    return `${sign}${Math.round(abs / 10_000).toLocaleString('ja-JP')}万円`;
  }
  return `${sign}${Math.round(abs).toLocaleString('ja-JP')}円`;
}

export function formatYenExact(amountYen: number | null | undefined): string {
  if (amountYen === null || amountYen === undefined || Number.isNaN(amountYen)) return '—';
  return `${Math.round(amountYen).toLocaleString('ja-JP')}円`;
}

export function formatRate(rate: number | null | undefined): string {
  if (rate === null || rate === undefined || Number.isNaN(rate)) return '—';
  // If backend stores rate as 0..100+ percentage vs 0..1 ratio, handle gracefully:
  // API_CONTRACT will specify exact convention; helper can be adjusted if needed.
  return `${rate.toFixed(1)}%`;
}

export function formatDeltaYen(delta: number | null | undefined): string {
  if (delta === null || delta === undefined || Number.isNaN(delta)) return '—';
  if (delta === 0) return '±0円';
  const prefix = delta > 0 ? '+' : '';
  return `${prefix}${formatYen(delta)}`;
}

export function formatDateShort(dateStr: string | null | undefined): string {
  if (!dateStr) return '—';
  return dateStr.slice(0, 10);
}

export function truncateText(text: string, maxChars: number): string {
  const chars = Array.from(text || '');
  if (chars.length <= maxChars) return text || '';
  return chars.slice(0, maxChars - 1).join('') + '…';
}

export function getExecutionRateColor(rate: number | null | undefined): string {
  if (rate === null || rate === undefined || Number.isNaN(rate)) return 'var(--text-muted)';
  if (rate < 50) return 'var(--note-rose)';
  if (rate < 75) return 'var(--note-amber)';
  if (rate <= 105) return 'var(--note-emerald)';
  return 'var(--accent-fund)';
}

export function getSeverityStyle(severity: string): {
  color: string;
  bg: string;
  border: string;
  label: string;
} {
  const s = (severity || '').toLowerCase();
  if (s === 'error' || s === 'high' || s === 'critical') {
    return {
      color: 'var(--note-rose)',
      bg: 'var(--note-rose-bg)',
      border: 'var(--note-rose-border)',
      label: s === 'critical' ? 'Critical' : 'Error',
    };
  }
  if (s === 'warning' || s === 'warn' || s === 'medium') {
    return {
      color: 'var(--note-amber)',
      bg: 'var(--note-amber-bg)',
      border: 'var(--note-amber-border)',
      label: 'Warn',
    };
  }
  return {
    color: 'var(--note-sky)',
    bg: 'var(--note-sky-bg)',
    border: 'var(--note-sky-border)',
    label: 'Info',
  };
}

export function getRuleLabel(ruleCode: string): string {
  switch (ruleCode) {
    case 'DEEP_SUBCONTRACT':
      return '多段階再委託';
    case 'SINGLE_BID_HIGH':
      return '高額一者応札・随意契約';
    case 'LOW_EXECUTION':
      return '低執行率';
    case 'KPI_DRIFT':
      return 'KPI未達・乖離';
    case 'POLICY_OVERLAP':
      return '類似・重複事業';
    case 'HIGH_CARRYOVER':
      return '高額繰越';
    default:
      return ruleCode;
  }
}
