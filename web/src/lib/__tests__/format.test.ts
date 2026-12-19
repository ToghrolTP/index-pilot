import { describe, expect, it } from 'vitest';
import { computeBarWidths, formatCompactRows, formatMs, formatSpeedup } from '../format';

describe('format helpers', () => {
  it('formats durations, rows, and speedup cleanly', () => {
    expect(formatMs(0.42)).toBe('0.42 ms');
    expect(formatMs(125.4)).toBe('125 ms');
    expect(formatCompactRows(120_000)).toBe('120k');
    expect(formatSpeedup(20)).toBe('20.0x');
  });

  it('scales comparison bars relative to max value', () => {
    const plan = (ms: number, cost: number) => ({
      execution_time_ms: ms,
      planning_time_ms: 0.1,
      total_cost: cost,
      startup_cost: 0,
      actual_rows: 10,
      shared_hit_blocks: 0,
      shared_read_blocks: 0,
      scan_types: [],
      raw_plan: [],
    });
    const bars = computeBarWidths(plan(100, 500), plan(25, 100));
    expect(bars.executionTime).toEqual({ beforePct: 100, afterPct: 25, afterOptimizedPct: null });
    expect(bars.totalCost).toEqual({ beforePct: 100, afterPct: 20, afterOptimizedPct: null });
  });
});
