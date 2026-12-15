import { component$ } from '@builder.io/qwik';
import { computeBarWidths, formatMs, formatPct, formatSpeedup } from '../lib/format';
import type { UiMessages } from '../lib/i18n';
import type { BenchmarkReport, PlanMetrics } from '../lib/types';

export interface BenchmarkPanelProps {
  t: UiMessages;
  baseline: PlanMetrics | null;
  benchmark: BenchmarkReport | null;
  isLoading: boolean;
}

function scanBadgeClass(scanType: string): string {
  if (scanType.includes('Seq')) {
    return 'g-label g-label-danger ltr-isolate';
  }
  if (scanType.includes('Index') || scanType.includes('Bitmap')) {
    return 'g-label g-label-positive ltr-isolate';
  }
  return 'g-label ltr-isolate';
}

function ComparisonBars(props: {
  title: string;
  beforeLabel: string;
  afterLabel: string;
  optLabel: string;
  beforeVal: string;
  afterVal: string;
  optVal: string | null;
  bars: { beforePct: number; afterPct: number; afterOptimizedPct: number | null };
}) {
  const rows = [
    { label: props.beforeLabel, valueText: props.beforeVal, pct: props.bars.beforePct, color: '#fb4934' },
    { label: props.afterLabel, valueText: props.afterVal, pct: props.bars.afterPct, color: '#b8bb26' },
  ];
  if (props.bars.afterOptimizedPct !== null && props.optVal !== null) {
    rows.push({
      label: props.optLabel,
      valueText: props.optVal,
      pct: props.bars.afterOptimizedPct,
      color: '#fabd2f',
    });
  }

  return (
    <div class="g-bar-card">
      <h3 class="g-bar-title">{props.title}</h3>
      <div style="display: flex; flex-direction: column; gap: 10px;">
        {rows.map((row) => (
          <div key={row.label} dir="ltr" class="ltr-isolate">
            <div style="display: flex; justify-content: space-between; font-size: 12px; margin-bottom: 4px;">
              <span style="color: var(--g-color-text-secondary);">{row.label}</span>
              <span class="mono tabular-nums">{row.valueText}</span>
            </div>
            <svg width="100%" height="12" viewBox="0 0 100 12" preserveAspectRatio="none" role="img" aria-label={row.label}>
              <rect x="0" y="0" width="100" height="12" rx="3" fill="rgba(235, 219, 178, 0.1)" />
              <rect x="0" y="0" width={Math.max(2, row.pct)} height="12" rx="3" fill={row.color} />
            </svg>
          </div>
        ))}
      </div>
    </div>
  );
}

export const BenchmarkPanel = component$<BenchmarkPanelProps>((props) => {
  const { t, baseline, benchmark, isLoading } = props;
  const before = benchmark?.before ?? baseline;
  const after = benchmark?.after ?? null;
  const afterOpt = benchmark?.after_optimized ?? null;
  const bars = before && after ? computeBarWidths(before, after, afterOpt) : null;

  return (
    <section class="g-card">
      <div class="g-card-header">
        <h2 class="g-card-title">{benchmark ? t.benchmarkHeading : t.baselineHeading}</h2>
      </div>

      {isLoading ? (
        <div class="g-suggestion-list" aria-busy="true">
          <div class="g-skeleton" style="width: 65%;" />
          <div class="g-skeleton" style="width: 100%; height: 96px;" />
        </div>
      ) : !before ? (
        <p class="g-empty-state">{t.benchmarkEmpty}</p>
      ) : (
        <div>
          {benchmark && (
            <div class="g-kpi-grid">
              <div class="g-kpi-tile">
                <div class="g-kpi-label">{t.speedupKpi}</div>
                <div class="g-kpi-value ltr-isolate tabular-nums">
                  {formatSpeedup(benchmark.speedup.execution_time_speedup)}
                </div>
              </div>
              <div class="g-kpi-tile">
                <div class="g-kpi-label">{t.latencyReductionKpi}</div>
                <div class="g-kpi-value ltr-isolate tabular-nums">
                  {formatPct(benchmark.speedup.execution_time_reduction_pct)}
                </div>
              </div>
              <div class="g-kpi-tile">
                <div class="g-kpi-label">{t.readReductionKpi}</div>
                <div class="g-kpi-value ltr-isolate tabular-nums">
                  {formatPct(benchmark.speedup.shared_read_reduction_pct)}
                </div>
              </div>
            </div>
          )}

          <div class="g-table-wrap">
            <table class="g-table">
              <thead>
                <tr>
                  <th>{t.metricCol}</th>
                  <th>{t.beforeCol}</th>
                  {after && <th>{t.afterIndexesCol}</th>}
                  {afterOpt && <th>{t.afterOptimizedCol}</th>}
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td>{t.execTimeLabel}</td>
                  <td class="mono ltr-isolate tabular-nums">{formatMs(before.execution_time_ms)}</td>
                  {after && (
                    <td class="mono ltr-isolate tabular-nums">{formatMs(after.execution_time_ms)}</td>
                  )}
                  {afterOpt && (
                    <td class="mono ltr-isolate tabular-nums">{formatMs(afterOpt.execution_time_ms)}</td>
                  )}
                </tr>
                <tr>
                  <td>{t.planningTimeLabel}</td>
                  <td class="mono ltr-isolate tabular-nums">{formatMs(before.planning_time_ms)}</td>
                  {after && (
                    <td class="mono ltr-isolate tabular-nums">{formatMs(after.planning_time_ms)}</td>
                  )}
                  {afterOpt && (
                    <td class="mono ltr-isolate tabular-nums">{formatMs(afterOpt.planning_time_ms)}</td>
                  )}
                </tr>
                <tr>
                  <td>{t.totalCostLabel}</td>
                  <td class="mono ltr-isolate tabular-nums">{before.total_cost.toFixed(1)}</td>
                  {after && (
                    <td class="mono ltr-isolate tabular-nums">{after.total_cost.toFixed(1)}</td>
                  )}
                  {afterOpt && (
                    <td class="mono ltr-isolate tabular-nums">{afterOpt.total_cost.toFixed(1)}</td>
                  )}
                </tr>
                <tr>
                  <td>{t.sharedHitLabel}</td>
                  <td class="mono ltr-isolate tabular-nums">{before.shared_hit_blocks}</td>
                  {after && <td class="mono ltr-isolate tabular-nums">{after.shared_hit_blocks}</td>}
                  {afterOpt && (
                    <td class="mono ltr-isolate tabular-nums">{afterOpt.shared_hit_blocks}</td>
                  )}
                </tr>
                <tr>
                  <td>{t.sharedReadLabel}</td>
                  <td class="mono ltr-isolate tabular-nums">{before.shared_read_blocks}</td>
                  {after && <td class="mono ltr-isolate tabular-nums">{after.shared_read_blocks}</td>}
                  {afterOpt && (
                    <td class="mono ltr-isolate tabular-nums">{afterOpt.shared_read_blocks}</td>
                  )}
                </tr>
                <tr>
                  <td>{t.actualRowsLabel}</td>
                  <td class="mono ltr-isolate tabular-nums">{before.actual_rows}</td>
                  {after && <td class="mono ltr-isolate tabular-nums">{after.actual_rows}</td>}
                  {afterOpt && <td class="mono ltr-isolate tabular-nums">{afterOpt.actual_rows}</td>}
                </tr>
                <tr>
                  <td>{t.scanTypesLabel}</td>
                  <td>
                    <div class="g-topbar-group">
                      {before.scan_types.length === 0 ? '—' : before.scan_types.map((s) => (
                        <span key={s} class={scanBadgeClass(s)}>{s}</span>
                      ))}
                    </div>
                  </td>
                  {after && (
                    <td>
                      <div class="g-topbar-group">
                        {after.scan_types.length === 0 ? '—' : after.scan_types.map((s) => (
                          <span key={s} class={scanBadgeClass(s)}>{s}</span>
                        ))}
                      </div>
                    </td>
                  )}
                  {afterOpt && (
                    <td>
                      <div class="g-topbar-group">
                        {afterOpt.scan_types.length === 0 ? '—' : afterOpt.scan_types.map((s) => (
                          <span key={s} class={scanBadgeClass(s)}>{s}</span>
                        ))}
                      </div>
                    </td>
                  )}
                </tr>
              </tbody>
            </table>
          </div>

          {bars && after && (
            <div class="g-bars-grid">
              <ComparisonBars
                title={t.barsExecTitle}
                beforeLabel={t.beforeCol}
                afterLabel={t.afterIndexesCol}
                optLabel={t.afterOptimizedCol}
                beforeVal={formatMs(before.execution_time_ms)}
                afterVal={formatMs(after.execution_time_ms)}
                optVal={afterOpt ? formatMs(afterOpt.execution_time_ms) : null}
                bars={bars.executionTime}
              />
              <ComparisonBars
                title={t.barsCostTitle}
                beforeLabel={t.beforeCol}
                afterLabel={t.afterIndexesCol}
                optLabel={t.afterOptimizedCol}
                beforeVal={before.total_cost.toFixed(1)}
                afterVal={after.total_cost.toFixed(1)}
                optVal={afterOpt ? afterOpt.total_cost.toFixed(1) : null}
                bars={bars.totalCost}
              />
            </div>
          )}

          <details style="margin-top: 12px;">
            <summary class="g-card-subtitle" style="cursor: pointer;">
              {t.rawExplainSummary}
            </summary>
            <pre class="g-code-block ltr-isolate" dir="ltr" style="margin-top: 8px; max-height: 280px;">
              <code>{JSON.stringify((after ?? before).raw_plan, null, 2)}</code>
            </pre>
          </details>
        </div>
      )}
    </section>
  );
});
