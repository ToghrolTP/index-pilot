import { component$, useSignal, type PropFunction } from '@builder.io/qwik';
import { dirForLang, type UiMessages } from '../lib/i18n';
import type { AnalysisResult, Lang } from '../lib/types';

export interface AnalysisPanelProps {
  lang: Lang;
  t: UiMessages;
  analysis: AnalysisResult | null;
  isLoading: boolean;
  onCopy$: PropFunction<(text: string) => void>;
}

export const AnalysisPanel = component$<AnalysisPanelProps>((props) => {
  const { lang, t, analysis, isLoading } = props;
  const rec = analysis?.recommendation ?? null;
  const copiedKey = useSignal<string | null>(null);

  return (
    <section class="ring-island" aria-labelledby="analysis-heading">
      <div class="ring-island-header">
        <h2 id="analysis-heading" class="ring-h2">
          {t.analysisHeading}
        </h2>
        {rec && (
          <div class="app-row">
            <span class="ring-tag ring-tag-main ring-mono ring-ltr">{rec.provider_used}</span>
            <span class="ring-tag ring-tag-purple ring-mono ring-ltr">
              {rec.lang.toUpperCase()}
            </span>
          </div>
        )}
      </div>

      <div class="ring-island-content">
        {isLoading ? (
          <div class="app-stack">
            <div class="ring-progress">
              <div class="ring-progress-line is-indeterminate" />
            </div>
            <p class="ring-muted">{t.analyzingBtn}</p>
          </div>
        ) : !rec ? (
          <p class="ring-muted">{t.analysisEmpty}</p>
        ) : (
          <div class="app-stack">
            {rec.lang !== lang && (
              <div class="ring-banner is-warning" role="status">
                <span>{t.analysisLangMismatchHint}</span>
              </div>
            )}

            <div class="app-stack-tight">
              <h4 class="ring-h4">{t.bottleneckHeading}</h4>
              <p dir={dirForLang(rec.lang)}>{rec.bottleneck_summary}</p>
            </div>

            <div class="app-stack-sm">
              <h4 class="ring-h4">{t.suggestedIndexesHeading}</h4>
              {rec.suggested_indexes.length === 0 ? (
                <p class="ring-muted ring-text-small">{t.noIndexesSuggested}</p>
              ) : (
                <div class="app-stack-sm">
                  {rec.suggested_indexes.map((idx, i) => {
                    const key = `${idx.name}-${i}`;
                    return (
                      <div key={key} class="suggestion-box">
                        <div class="app-between">
                          <div class="app-row">
                            <span class="ring-tag ring-tag-main ring-mono ring-ltr">
                              {idx.name}
                            </span>
                            <span class="ring-tag ring-tag-outline ring-mono ring-ltr">
                              {idx.table}
                            </span>
                          </div>
                          <button
                            type="button"
                            class="ring-btn ring-btn-s"
                            onClick$={async () => {
                              await props.onCopy$(idx.ddl);
                              copiedKey.value = key;
                              setTimeout(() => {
                                if (copiedKey.value === key) copiedKey.value = null;
                              }, 1500);
                            }}
                          >
                            {copiedKey.value === key ? t.copiedShort : t.copyBtn}
                          </button>
                        </div>

                        <pre class="ring-code ring-ltr" dir="ltr">
                          <code>{idx.ddl}</code>
                        </pre>

                        {idx.rationale && (
                          <p dir={dirForLang(rec.lang)} class="ring-text-small ring-muted">
                            {idx.rationale}
                          </p>
                        )}
                      </div>
                    );
                  })}
                </div>
              )}
            </div>

            {rec.optimized_query && (
              <div>
                <div class="app-section-head">
                  <h4 class="ring-h4">{t.rewrittenQueryHeading}</h4>
                  <button
                    type="button"
                    class="ring-btn ring-btn-s"
                    onClick$={async () => {
                      if (rec.optimized_query) {
                        await props.onCopy$(rec.optimized_query);
                        copiedKey.value = 'rewritten';
                        setTimeout(() => {
                          if (copiedKey.value === 'rewritten') copiedKey.value = null;
                        }, 1500);
                      }
                    }}
                  >
                    {copiedKey.value === 'rewritten' ? t.copiedShort : t.copyBtn}
                  </button>
                </div>
                <pre class="ring-code ring-ltr" dir="ltr">
                  <code>{rec.optimized_query}</code>
                </pre>
              </div>
            )}
          </div>
        )}
      </div>
    </section>
  );
});
