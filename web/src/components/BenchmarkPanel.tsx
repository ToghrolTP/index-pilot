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

function scanTagClass(scan: string): string {
  if (scan.includes('Seq')) return 'ring-tag ring-tag-error ring-ltr';
  if (scan.includes('Index') || scan.includes('Bitmap')) return 'ring-tag ring-tag-success ring-ltr';
  return 'ring-tag ring-ltr';
}

function BarCard(props: {
  title: string;
  items: { label: string; value: string; pct: number; cls: string }[];
}) {
  return (
    <div class="suggestion-box">
      <h4 class="ring-h4">{props.title}</h4>
      {props.items.map((item) => (
        <div key={item.label} class="bar-row">
          <div class="app-between ring-text-small">
            <span>{item.label}</span>
            <span class="ring-mono ring-ltr">{item.value}</span>
          </div>
          <div class="ring-progress">
            <div class={`ring-progress-line ${item.cls}`} style={`width: ${Math.max(2, item.pct)}%;`} />
          </div>
        </div>
      ))}
    </div>
  );
}

export const BenchmarkPanel = component$<BenchmarkPanelProps>(
  ({ t, baseline, benchmark, isLoading }) => {
    const before = benchmark?.before ?? baseline;
    const after = benchmark?.after ?? null;
    const afterOpt = benchmark?.after_optimized ?? null;
    const bars = before && after ? computeBarWidths(before, after, afterOpt) : null;
    const plans = [before, after, afterOpt].filter((p): p is PlanMetrics => p !== null);

    return (
      <section class="ring-island" aria-labelledby="benchmark-heading">
        <div class="ring-island-header">
          <h2 id="benchmark-heading" class="ring-h2">
            {benchmark ? t.benchmarkHeading : t.baselineHeading}
          </h2>
        </div>

        <div class="ring-island-content">
          {isLoading ? (
            <div class="app-stack">
              <div class="ring-progress">
                <div class="ring-progress-line is-indeterminate" />
              </div>
              <p class="ring-muted">{t.benchmarkingBtn}</p>
            </div>
          ) : !before ? (
            <p class="ring-muted">{t.benchmarkEmpty}</p>
          ) : (
            <div class="app-stack">
              {benchmark && (
                <div class="kpi-grid">
                  <div class="kpi-card">
                    <div class="ring-text-small ring-muted">{t.speedupKpi}</div>
                    <div class="kpi-value ring-ltr">
                      {formatSpeedup(benchmark.speedup.execution_time_speedup)}
                    </div>
                    <div class="ring-text-small ring-muted ring-mono ring-ltr">
                      {formatMs(before.execution_time_ms)} →{' '}
                      {formatMs(benchmark.after.execution_time_ms)}
                    </div>
                  </div>
                  <div class="kpi-card">
                    <div class="ring-text-small ring-muted">{t.latencyReductionKpi}</div>
                    <div class="kpi-value ring-ltr">
                      {formatPct(benchmark.speedup.execution_time_reduction_pct)}
                    </div>
                    <div class="ring-text-small ring-muted">
                      {t.costReductionKpi}:{' '}
                      <span class="ring-mono ring-ltr">
                        {formatPct(benchmark.speedup.cost_reduction_pct)}
                      </span>
                    </div>
                  </div>
                  <div class="kpi-card">
                    <div class="ring-text-small ring-muted">{t.readReductionKpi}</div>
                    <div class="kpi-value ring-ltr">
                      {formatPct(benchmark.speedup.shared_read_reduction_pct)}
                    </div>
                    <div class="ring-text-small ring-muted ring-mono ring-ltr">
                      {before.shared_read_blocks} → {benchmark.after.shared_read_blocks}
                    </div>
                  </div>
                </div>
              )}

              <div class="ring-table-wrap">
                <table class="ring-table">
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
                      <th>{t.execTimeLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i} class="ring-mono ring-ltr">
                          {formatMs(p.execution_time_ms)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <th>{t.planningTimeLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i} class="ring-mono ring-ltr">
                          {formatMs(p.planning_time_ms)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <th>{t.totalCostLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i} class="ring-mono ring-ltr">
                          {p.total_cost.toFixed(1)}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <th>{t.sharedHitLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i} class="ring-mono ring-ltr">
                          {p.shared_hit_blocks}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <th>{t.sharedReadLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i} class="ring-mono ring-ltr">
                          {p.shared_read_blocks}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <th>{t.actualRowsLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i} class="ring-mono ring-ltr">
                          {p.actual_rows}
                        </td>
                      ))}
                    </tr>
                    <tr>
                      <th>{t.scanTypesLabel}</th>
                      {plans.map((p, i) => (
                        <td key={i}>
                          <div class="app-row">
                            {p.scan_types.length === 0
                              ? t.noData
                              : p.scan_types.map((s) => (
                                  <span key={s} class={scanTagClass(s)}>
                                    {s}
                                  </span>
                                ))}
                          </div>
                        </td>
                      ))}
                    </tr>
                  </tbody>
                </table>
              </div>

              {bars && after && (
                <div class="bars-grid">
                  <BarCard
                    title={t.barsExecTitle}
                    items={[
                      {
                        label: t.beforeCol,
                        value: formatMs(before.execution_time_ms),
                        pct: bars.executionTime.beforePct,
                        cls: 'is-error',
                      },
                      {
                        label: t.afterIndexesCol,
                        value: formatMs(after.execution_time_ms),
                        pct: bars.executionTime.afterPct,
                        cls: 'is-success',
                      },
                      ...(afterOpt && bars.executionTime.afterOptimizedPct !== null
                        ? [
                            {
                              label: t.afterOptimizedCol,
                              value: formatMs(afterOpt.execution_time_ms),
                              pct: bars.executionTime.afterOptimizedPct,
                              cls: '',
                            },
                          ]
                        : []),
                    ]}
                  />
                  <BarCard
                    title={t.barsCostTitle}
                    items={[
                      {
                        label: t.beforeCol,
                        value: before.total_cost.toFixed(1),
                        pct: bars.totalCost.beforePct,
                        cls: 'is-error',
                      },
                      {
                        label: t.afterIndexesCol,
                        value: after.total_cost.toFixed(1),
                        pct: bars.totalCost.afterPct,
                        cls: 'is-success',
                      },
                      ...(afterOpt && bars.totalCost.afterOptimizedPct !== null
                        ? [
                            {
                              label: t.afterOptimizedCol,
                              value: afterOpt.total_cost.toFixed(1),
                              pct: bars.totalCost.afterOptimizedPct,
                              cls: '',
                            },
                          ]
                        : []),
                    ]}
                  />
                </div>
              )}

              <details class="raw-details">
                <summary>{t.rawExplainSummary}</summary>
                <pre class="ring-code ring-ltr raw-code" dir="ltr">
                  <code>{JSON.stringify((after ?? before).raw_plan, null, 2)}</code>
                </pre>
              </details>
            </div>
          )}
        </div>
      </section>
    );
  },
);
