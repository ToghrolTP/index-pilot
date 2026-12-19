import type { PlanMetrics } from './types';

export function formatMs(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) return '0 ms';
  if (ms < 1) return `${ms.toFixed(2)} ms`;
  if (ms < 100) return `${ms.toFixed(1)} ms`;
  return `${Math.round(ms)} ms`;
}

export function formatCompactRows(rows: number): string {
  if (!Number.isFinite(rows) || rows <= 0) return '0';
  if (rows >= 1_000_000) return `${Number((rows / 1_000_000).toFixed(2))}M`;
  if (rows >= 1_000) return `${Number((rows / 1_000).toFixed(1))}k`;
  return String(Math.round(rows));
}

export function formatPct(pct: number): string {
  return Number.isFinite(pct) ? `${pct.toFixed(1)}%` : '0%';
}

export function formatSpeedup(ratio: number): string {
  if (!Number.isFinite(ratio) || ratio <= 0) return '0.00x';
  return ratio >= 10 ? `${ratio.toFixed(1)}x` : `${ratio.toFixed(2)}x`;
}

function scaleBars(before: number, after: number, opt: number | null) {
  const maxVal = Math.max(0, before, after, opt ?? 0);
  const pct = (v: number) => (maxVal > 0 ? Math.min(100, Math.round((Math.max(0, v) / maxVal) * 100)) : 0);
  return {
    beforePct: pct(before),
    afterPct: pct(after),
    afterOptimizedPct: opt === null ? null : pct(opt),
  };
}

export function computeBarWidths(
  before: PlanMetrics,
  after: PlanMetrics,
  afterOptimized: PlanMetrics | null = null,
) {
  return {
    executionTime: scaleBars(
      before.execution_time_ms,
      after.execution_time_ms,
      afterOptimized?.execution_time_ms ?? null,
    ),
    totalCost: scaleBars(
      before.total_cost,
      after.total_cost,
      afterOptimized?.total_cost ?? null,
    ),
  };
}
