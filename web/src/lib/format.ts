import type { PlanMetrics } from './types';

export interface BarTriple {
  beforePct: number;
  afterPct: number;
  afterOptimizedPct: number | null;
}

export interface BarComparison {
  executionTime: BarTriple;
  totalCost: BarTriple;
}

export function formatMs(ms: number): string {
  if (!Number.isFinite(ms) || ms < 0) {
    return '0 ms';
  }
  if (ms < 1) {
    return `${ms.toFixed(2)} ms`;
  }
  if (ms < 100) {
    return `${ms.toFixed(1)} ms`;
  }
  return `${Math.round(ms)} ms`;
}

export function formatCompactRows(rows: number): string {
  if (!Number.isFinite(rows) || rows <= 0) {
    return '0';
  }
  if (rows >= 1_000_000) {
    const val = rows / 1_000_000;
    return `${Number.isInteger(val) ? val : Number(val.toFixed(2))}M`;
  }
  if (rows >= 1_000) {
    const val = rows / 1_000;
    return `${Number.isInteger(val) ? val : Number(val.toFixed(1))}k`;
  }
  return String(Math.round(rows));
}

export function formatPct(pct: number): string {
  if (!Number.isFinite(pct)) {
    return '0%';
  }
  return `${pct.toFixed(1)}%`;
}

export function formatSpeedup(ratio: number): string {
  if (!Number.isFinite(ratio) || ratio <= 0) {
    return '0.00x';
  }
  if (ratio >= 10) {
    return `${ratio.toFixed(1)}x`;
  }
  return `${ratio.toFixed(2)}x`;
}

function scaleGroup(before: number, after: number, afterOptimized: number | null): BarTriple {
  const safeBefore = Math.max(0, before);
  const safeAfter = Math.max(0, after);
  const safeOpt = afterOptimized === null ? null : Math.max(0, afterOptimized);

  const maxVal = Math.max(safeBefore, safeAfter, safeOpt ?? 0);
  if (maxVal === 0) {
    return {
      beforePct: 0,
      afterPct: 0,
      afterOptimizedPct: safeOpt === null ? null : 0,
    };
  }

  const clampPct = (val: number) => Math.min(100, Math.max(0, Math.round((val / maxVal) * 1000) / 10));

  return {
    beforePct: clampPct(safeBefore),
    afterPct: clampPct(safeAfter),
    afterOptimizedPct: safeOpt === null ? null : clampPct(safeOpt),
  };
}

export function computeBarWidths(
  before: PlanMetrics,
  after: PlanMetrics,
  afterOptimized: PlanMetrics | null = null,
): BarComparison {
  return {
    executionTime: scaleGroup(
      before.execution_time_ms,
      after.execution_time_ms,
      afterOptimized ? afterOptimized.execution_time_ms : null,
    ),
    totalCost: scaleGroup(
      before.total_cost,
      after.total_cost,
      afterOptimized ? afterOptimized.total_cost : null,
    ),
  };
}
