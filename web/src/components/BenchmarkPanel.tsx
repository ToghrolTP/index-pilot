import { component$ } from '@builder.io/qwik';
import { computeBarWidths, formatMs, formatPct, formatSpeedup } from '../lib/format';
import type { UiMessages } from '../lib/i18n';
import type { BenchmarkReport, PlanMetrics } from '../lib/types';
import { Icon } from './Icon';

export interface BenchmarkPanelProps {
  t: UiMessages;
  baseline: PlanMetrics | null;
  benchmark: BenchmarkReport | null;
  isLoading: boolean;
}

function scanPillClass(scanType: string): string {
  if (scanType.includes('Seq')) {
    return 'm3-tonal-pill is-error md-typescale-label-small ltr-isolate';
  }
  if (scanType.includes('Index') || scanType.includes('Bitmap')) {
    return 'm3-tonal-pill is-success md-typescale-label-small ltr-isolate';
  }
  return 'm3-tonal-pill md-typescale-label-small ltr-isolate';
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
    {
      label: props.beforeLabel,
      valueText: props.beforeVal,
      ratio: Math.min(1, Math.max(0.02, props.bars.beforePct / 100)),
      toneClass: 'is-before',
    },
    {
      label: props.afterLabel,
      valueText: props.afterVal,
      ratio: Math.min(1, Math.max(0.02, props.bars.afterPct / 100)),
      toneClass: 'is-after',
    },
  ];
  if (props.bars.afterOptimizedPct !== null && props.optVal !== null) {
    rows.push({
      label: props.optLabel,
      valueText: props.optVal,
      ratio: Math.min(1, Math.max(0.02, props.bars.afterOptimizedPct / 100)),
      toneClass: 'is-opt',
    });
  }

  return (
    <md-outlined-card class="m3-bar-card">
      <div class="m3-bar-card-inner">
        <h3 class="m3-bar-title md-typescale-title-small">{props.title}</h3>
        <div class="m3-bar-rows">
          {rows.map((row) => (
            <div key={row.label} class="m3-bar-row">
              <div class="m3-bar-meta md-typescale-body-small">
                <span>{row.label}</span>
                <span dir="ltr" class="mono tabular-nums ltr-isolate">
                  {row.valueText}
                </span>
              </div>
              <md-linear-progress
                class={`m3-metric-progress ${row.toneClass}`}
                value={row.ratio}
                max={1}
              />
            </div>
          ))}
        </div>
      </div>
    </md-outlined-card>
  );
}

export const BenchmarkPanel = component$<BenchmarkPanelProps>((props) => {
  const { t, baseline, benchmark, isLoading } = props;
  const before = benchmark?.before ?? baseline;
  const after = benchmark?.after ?? null;
  const afterOpt = benchmark?.after_optimized ?? null;
  const bars = before && after ? computeBarWidths(before, after, afterOpt) : null;

  const tableVars = {
    '--col-before': `"${t.beforeCol}"`,
    '--col-after': `"${t.afterIndexesCol}"`,
    '--col-opt': `"${t.afterOptimizedCol}"`,
  } as Record<string, string>;

  return (
    <section class="m3-section" aria-labelledby="benchmark-panel-heading">
      <md-filled-card class="m3-surface-card m3-benchmark-card">
        <div class="m3-card-content">
          <div class="m3-card-header">
            <div class="m3-card-title-group">
              <div class="m3-section-icon is-success" aria-hidden="true">
                <Icon name="speed" filled />
              </div>
              <h2 id="benchmark-panel-heading" class="m3-card-title md-typescale-title-medium">
                {benchmark ? t.benchmarkHeading : t.baselineHeading}
              </h2>
            </div>
          </div>

          {isLoading ? (
            <div class="m3-stack" aria-busy="true">
              <md-linear-progress indeterminate four-color />
              <div class="m3-skeleton" style="width: 65%;" />
              <div class="m3-skeleton" style="width: 100%; height: 96px;" />
            </div>
          ) : !before ? (
            <p class="m3-empty-note md-typescale-body-medium">{t.benchmarkEmpty}</p>
          ) : (
            <div class="m3-stack">
              {benchmark && (
                <div class="m3-kpi-grid">
                  <div class="m3-kpi-card is-primary">
                    <span class="m3-kpi-label md-typescale-label-medium">{t.speedupKpi}</span>
                    <span class="m3-kpi-value md-typescale-display-small ltr-isolate tabular-nums">
                      {formatSpeedup(benchmark.speedup.execution_time_speedup)}
                    </span>
                    <span class="m3-kpi-sub md-typescale-body-small mono ltr-isolate tabular-nums">
                      {formatMs(before.execution_time_ms)} {'->'}{' '}
                      {formatMs(benchmark.after.execution_time_ms)}
                    </span>
                  </div>

                  <div class="m3-kpi-card is-success">
                    <span class="m3-kpi-label md-typescale-label-medium">
                      {t.latencyReductionKpi}
                    </span>
                    <span class="m3-kpi-value md-typescale-display-small ltr-isolate tabular-nums">
                      {formatPct(benchmark.speedup.execution_time_reduction_pct)}
                    </span>
                    <span class="m3-kpi-sub md-typescale-body-small">
                      {t.costReductionKpi}:{' '}
                      <span class="mono ltr-isolate tabular-nums">
                        {formatPct(benchmark.speedup.cost_reduction_pct)}
                      </span>
                    </span>
                  </div>

                  <div class="m3-kpi-card is-tertiary">
                    <span class="m3-kpi-label md-typescale-label-medium">
                      {t.readReductionKpi}
                    </span>
                    <span class="m3-kpi-value md-typescale-display-small ltr-isolate tabular-nums">
                      {formatPct(benchmark.speedup.shared_read_reduction_pct)}
                    </span>
                    <span class="m3-kpi-sub md-typescale-body-small mono ltr-isolate tabular-nums">
                      {before.shared_read_blocks} {'->'} {benchmark.after.shared_read_blocks}
                    </span>
                  </div>
                </div>
              )}

              <div
                tabIndex={0}
                role="region"
                aria-labelledby="benchmark-table-caption"
                class="m3-table-wrap"
              >
                <table class="m3-data-table" style={tableVars}>
                  <caption id="benchmark-table-caption" class="sr-only">
                    {t.tableCaption}
                  </caption>
                  <thead>
                    <tr>
                      <th scope="col">{t.metricCol}</th>
                      <th scope="col">{t.beforeCol}</th>
                      {after && <th scope="col">{t.afterIndexesCol}</th>}
                      {afterOpt && <th scope="col">{t.afterOptimizedCol}</th>}
                    </tr>
                  </thead>
                  <tbody>
                    <tr>
                      <th scope="row">{t.execTimeLabel}</th>
                      <td class="mono ltr-isolate tabular-nums">
                        {formatMs(before.execution_time_ms)}
                      </td>
                      {after && (
                        <td class="mono ltr-isolate tabular-nums">
                          {formatMs(after.execution_time_ms)}
                        </td>
                      )}
                      {afterOpt && (
                        <td class="mono ltr-isolate tabular-nums">
                          {formatMs(afterOpt.execution_time_ms)}
                        </td>
                      )}
                    </tr>
                    <tr>
                      <th scope="row">{t.planningTimeLabel}</th>
                      <td class="mono ltr-isolate tabular-nums">
                        {formatMs(before.planning_time_ms)}
                      </td>
                      {after && (
                        <td class="mono ltr-isolate tabular-nums">
                          {formatMs(after.planning_time_ms)}
                        </td>
                      )}
                      {afterOpt && (
                        <td class="mono ltr-isolate tabular-nums">
                          {formatMs(afterOpt.planning_time_ms)}
                        </td>
                      )}
                    </tr>
                    <tr>
                      <th scope="row">{t.totalCostLabel}</th>
                      <td class="mono ltr-isolate tabular-nums">{before.total_cost.toFixed(1)}</td>
                      {after && (
                        <td class="mono ltr-isolate tabular-nums">{after.total_cost.toFixed(1)}</td>
                      )}
                      {afterOpt && (
                        <td class="mono ltr-isolate tabular-nums">
                          {afterOpt.total_cost.toFixed(1)}
                        </td>
                      )}
                    </tr>
                    <tr>
                      <th scope="row">{t.sharedHitLabel}</th>
                      <td class="mono ltr-isolate tabular-nums">{before.shared_hit_blocks}</td>
                      {after && (
                        <td class="mono ltr-isolate tabular-nums">{after.shared_hit_blocks}</td>
                      )}
                      {afterOpt && (
                        <td class="mono ltr-isolate tabular-nums">{afterOpt.shared_hit_blocks}</td>
                      )}
                    </tr>
                    <tr>
                      <th scope="row">{t.sharedReadLabel}</th>
                      <td class="mono ltr-isolate tabular-nums">{before.shared_read_blocks}</td>
                      {after && (
                        <td class="mono ltr-isolate tabular-nums">{after.shared_read_blocks}</td>
                      )}
                      {afterOpt && (
                        <td class="mono ltr-isolate tabular-nums">
                          {afterOpt.shared_read_blocks}
                        </td>
                      )}
                    </tr>
                    <tr>
                      <th scope="row">{t.actualRowsLabel}</th>
                      <td class="mono ltr-isolate tabular-nums">{before.actual_rows}</td>
                      {after && <td class="mono ltr-isolate tabular-nums">{after.actual_rows}</td>}
                      {afterOpt && (
                        <td class="mono ltr-isolate tabular-nums">{afterOpt.actual_rows}</td>
                      )}
                    </tr>
                    <tr>
                      <th scope="row">{t.scanTypesLabel}</th>
                      <td>
                        <div class="m3-inline-cluster">
                          {before.scan_types.length === 0
                            ? t.noDataPlaceholder
                            : before.scan_types.map((s) => (
                                <span key={s} class={scanPillClass(s)}>
                                  {s}
                                </span>
                              ))}
                        </div>
                      </td>
                      {after && (
                        <td>
                          <div class="m3-inline-cluster">
                            {after.scan_types.length === 0
                              ? t.noDataPlaceholder
                              : after.scan_types.map((s) => (
                                  <span key={s} class={scanPillClass(s)}>
                                    {s}
                                  </span>
                                ))}
                          </div>
                        </td>
                      )}
                      {afterOpt && (
                        <td>
                          <div class="m3-inline-cluster">
                            {afterOpt.scan_types.length === 0
                              ? t.noDataPlaceholder
                              : afterOpt.scan_types.map((s) => (
                                  <span key={s} class={scanPillClass(s)}>
                                    {s}
                                  </span>
                                ))}
                          </div>
                        </td>
                      )}
                    </tr>
                  </tbody>
                </table>
              </div>

              {bars && after && (
                <div class="m3-bars-grid">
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

              <md-outlined-card class="m3-raw-card">
                <details class="m3-raw-details">
                  <summary class="m3-raw-summary md-typescale-label-large">
                    <md-ripple />
                    <md-focus-ring inward />
                    <Icon name="caret-down" class="m3-schema-caret" />
                    <span>{t.rawExplainSummary}</span>
                  </summary>
                  <div class="m3-raw-body">
                    <pre class="m3-code-block ltr-isolate m3-raw-pre" dir="ltr">
                      <code>{JSON.stringify((after ?? before).raw_plan, null, 2)}</code>
                    </pre>
                  </div>
                </details>
              </md-outlined-card>
            </div>
          )}
        </div>
      </md-filled-card>
    </section>
  );
});
