import { describe, expect, it } from 'vitest';
import {
  computeBarWidths,
  formatCompactRows,
  formatMs,
  formatPct,
  formatSpeedup,
} from '../format';
import type { PlanMetrics } from '../types';

function makePlan(execution_time_ms: number, total_cost: number): PlanMetrics {
  return {
    execution_time_ms,
    planning_time_ms: 0.2,
    total_cost,
    startup_cost: 0,
    actual_rows: 10,
    shared_hit_blocks: 5,
    shared_read_blocks: 10,
    scan_types: ['Seq Scan'],
    raw_plan: [],
  };
}

describe('format helpers', () => {
  it('formats durations, rows, percentages, and speedup ratios cleanly', () => {
    expect(formatMs(0.042)).toBe('0.04 ms');
    expect(formatMs(12.345)).toBe('12.3 ms');
    expect(formatMs(250.9)).toBe('251 ms');

    expect(formatCompactRows(0)).toBe('0');
    expect(formatCompactRows(950)).toBe('950');
    expect(formatCompactRows(25_000)).toBe('25k');
    expect(formatCompactRows(120_500)).toBe('120.5k');
    expect(formatCompactRows(1_250_000)).toBe('1.25M');

    expect(formatPct(96.47)).toBe('96.5%');
    expect(formatSpeedup(28.333)).toBe('28.3x');
    expect(formatSpeedup(1)).toBe('1.00x');
  });

  it('computes clamped Before/After comparison bar widths including zero and regressions', () => {
    const zeroBars = computeBarWidths(makePlan(0, 0), makePlan(0, 0));
    expect(zeroBars.executionTime).toEqual({ beforePct: 0, afterPct: 0, afterOptimizedPct: null });
    expect(zeroBars.totalCost).toEqual({ beforePct: 0, afterPct: 0, afterOptimizedPct: null });

    const speedupBars = computeBarWidths(makePlan(100, 1000), makePlan(10, 200), makePlan(5, 100));
    expect(speedupBars.executionTime).toEqual({ beforePct: 100, afterPct: 10, afterOptimizedPct: 5 });
    expect(speedupBars.totalCost).toEqual({ beforePct: 100, afterPct: 20, afterOptimizedPct: 10 });

    const regressionBars = computeBarWidths(makePlan(10, 50), makePlan(40, 200));
    expect(regressionBars.executionTime).toEqual({ beforePct: 25, afterPct: 100, afterOptimizedPct: null });
    expect(regressionBars.totalCost).toEqual({ beforePct: 25, afterPct: 100, afterOptimizedPct: null });
  });
});
