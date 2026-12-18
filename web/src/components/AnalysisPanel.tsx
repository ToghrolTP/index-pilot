import { component$, useSignal, type PropFunction } from '@builder.io/qwik';
import { dirForLang, type UiMessages } from '../lib/i18n';
import type { AnalysisResult, Lang } from '../lib/types';
import { Icon } from './Icon';

export interface AnalysisPanelProps {
  lang: Lang;
  t: UiMessages;
  analysis: AnalysisResult | null;
  isLoading: boolean;
  onCopy$: PropFunction<(text: string) => void>;
}

export const AnalysisPanel = component$<AnalysisPanelProps>((props) => {
  const { lang, t, analysis, isLoading, onCopy$ } = props;
  const rec = analysis?.recommendation ?? null;
  const copiedKey = useSignal<string | null>(null);

  return (
    <section class="m3-section" aria-labelledby="analysis-panel-heading">
      <md-filled-card class="m3-surface-card m3-analysis-card">
        <div class="m3-card-content">
          <div class="m3-card-header">
            <div class="m3-card-title-group">
              <div class="m3-section-icon is-tertiary" aria-hidden="true">
                <Icon name="sparkle" filled />
              </div>
              <h2 id="analysis-panel-heading" class="m3-card-title md-typescale-title-medium">
                {t.analysisHeading}
              </h2>
            </div>

            {rec && (
              <div class="m3-inline-cluster">
                <span class="m3-tonal-pill is-primary md-typescale-label-small ltr-isolate mono">
                  {rec.provider_used}
                </span>
                <span class="m3-tonal-pill md-typescale-label-small ltr-isolate mono">
                  {rec.lang.toUpperCase()}
                </span>
              </div>
            )}
          </div>

          {isLoading ? (
            <div class="m3-stack" aria-busy="true">
              <md-linear-progress indeterminate />
              <div class="m3-skeleton" style="width: 66%;" />
              <div class="m3-skeleton" style="width: 92%;" />
              <div class="m3-skeleton" style="width: 78%;" />
            </div>
          ) : !rec ? (
            <p class="m3-empty-note md-typescale-body-medium">{t.analysisEmpty}</p>
          ) : (
            <div class="m3-stack">
              {rec.lang !== lang && (
                <div class="m3-banner is-warning" role="status">
                  <Icon name="warning-circle" />
                  <span class="md-typescale-body-medium">{t.analysisLangMismatchHint}</span>
                </div>
              )}

              <div class="m3-subsection">
                <p class="m3-overline md-typescale-label-medium">{t.bottleneckHeading}</p>
                <p dir={dirForLang(rec.lang)} class="m3-prose md-typescale-body-large">
                  {rec.bottleneck_summary}
                </p>
              </div>

              <md-divider />

              <div class="m3-subsection">
                <p class="m3-overline md-typescale-label-medium">{t.suggestedIndexesHeading}</p>
                {rec.suggested_indexes.length === 0 ? (
                  <p class="m3-empty-note md-typescale-body-medium">{t.noIndexesSuggested}</p>
                ) : (
                  <div class="m3-stack-sm">
                    {rec.suggested_indexes.map((idx, i) => {
                      const key = `${idx.name}-${i}`;
                      const isCopied = copiedKey.value === key;
                      return (
                        <md-outlined-card key={key} class="m3-ddl-card">
                          <div class="m3-ddl-card-inner">
                            <div class="m3-card-header m3-tight-header">
                              <div class="m3-inline-cluster">
                                <span class="m3-tonal-pill is-primary md-typescale-label-medium ltr-isolate mono">
                                  {idx.name}
                                </span>
                                <span class="m3-tonal-pill md-typescale-label-small ltr-isolate mono">
                                  {idx.table}
                                </span>
                              </div>

                              <md-filled-tonal-button
                                onClick$={async () => {
                                  await onCopy$(idx.ddl);
                                  copiedKey.value = key;
                                  setTimeout(() => {
                                    if (copiedKey.value === key) {
                                      copiedKey.value = null;
                                    }
                                  }, 1600);
                                }}
                              >
                                <Icon name={isCopied ? 'check' : 'copy'} slot="icon" />
                                {isCopied ? t.copiedShort : t.copyBtn}
                              </md-filled-tonal-button>
                            </div>

                            <pre class="m3-code-block ltr-isolate" dir="ltr">
                              <code>{idx.ddl}</code>
                            </pre>

                            <p
                              dir={dirForLang(rec.lang)}
                              class="m3-rationale md-typescale-body-medium"
                            >
                              {idx.rationale}
                            </p>
                          </div>
                        </md-outlined-card>
                      );
                    })}
                  </div>
                )}
              </div>

              {rec.optimized_query && (
                <>
                  <md-divider />
                  <div class="m3-subsection">
                    <div class="m3-card-header m3-tight-header">
                      <p class="m3-overline md-typescale-label-medium">
                        {t.rewrittenQueryHeading}
                      </p>
                      <md-filled-tonal-button
                        onClick$={async () => {
                          if (rec.optimized_query) {
                            await onCopy$(rec.optimized_query);
                            copiedKey.value = 'rewritten-sql';
                            setTimeout(() => {
                              if (copiedKey.value === 'rewritten-sql') {
                                copiedKey.value = null;
                              }
                            }, 1600);
                          }
                        }}
                      >
                        <Icon
                          name={copiedKey.value === 'rewritten-sql' ? 'check' : 'copy'}
                          slot="icon"
                        />
                        {copiedKey.value === 'rewritten-sql' ? t.copiedShort : t.copyBtn}
                      </md-filled-tonal-button>
                    </div>
                    <pre class="m3-code-block ltr-isolate" dir="ltr">
                      <code>{rec.optimized_query}</code>
                    </pre>
                  </div>
                </>
              )}
            </div>
          )}
        </div>
      </md-filled-card>
    </section>
  );
});
