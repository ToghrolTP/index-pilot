import { component$, type PropFunction } from '@builder.io/qwik';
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
  const { lang, t, analysis, isLoading, onCopy$ } = props;
  const rec = analysis?.recommendation ?? null;

  return (
    <section class="g-card">
      <div class="g-card-header">
        <h2 class="g-card-title">{t.analysisHeading}</h2>
        {rec && (
          <div class="g-topbar-group">
            <span class="g-label g-label-info ltr-isolate mono">{rec.provider_used}</span>
            <span class="g-label ltr-isolate mono">{rec.lang.toUpperCase()}</span>
          </div>
        )}
      </div>

      {isLoading ? (
        <div class="g-suggestion-list" aria-busy="true">
          <div class="g-skeleton" style="width: 72%;" />
          <div class="g-skeleton" style="width: 94%;" />
          <div class="g-skeleton" style="width: 84%;" />
        </div>
      ) : !rec ? (
        <p class="g-empty-state">{t.analysisEmpty}</p>
      ) : (
        <div class="g-suggestion-list">
          {rec.lang !== lang && (
            <div class="g-alert g-alert-warning">
              <span>{t.analysisLangMismatchHint}</span>
            </div>
          )}

          <div>
            <p class="g-card-subtitle">{t.bottleneckHeading}</p>
            <p dir={dirForLang(rec.lang)} style="margin: 6px 0 0;">
              {rec.bottleneck_summary}
            </p>
          </div>

          <div>
            <p class="g-card-subtitle">{t.suggestedIndexesHeading}</p>
            {rec.suggested_indexes.length === 0 ? (
              <p class="g-empty-state">{t.noIndexesSuggested}</p>
            ) : (
              <div class="g-suggestion-list" style="margin-top: 8px;">
                {rec.suggested_indexes.map((idx, i) => (
                  <div key={`${idx.name}-${i}`} class="g-suggestion-card">
                    <div class="g-card-header" style="margin-bottom: 0;">
                      <div class="g-topbar-group">
                        <span class="g-label g-label-info ltr-isolate mono">{idx.name}</span>
                        <span class="g-label ltr-isolate mono">{idx.table}</span>
                      </div>
                      <button
                        type="button"
                        class="g-btn g-btn-m g-btn-outlined"
                        onClick$={() => onCopy$(idx.ddl)}
                      >
                        {t.copyBtn}
                      </button>
                    </div>
                    <pre class="g-code-block ltr-isolate" dir="ltr">
                      <code>{idx.ddl}</code>
                    </pre>
                    <p dir={dirForLang(rec.lang)} style="margin: 0; color: var(--g-color-text-secondary);">
                      {idx.rationale}
                    </p>
                  </div>
                ))}
              </div>
            )}
          </div>

          {rec.optimized_query && (
            <div>
              <div class="g-card-header" style="margin-bottom: 6px;">
                <p class="g-card-subtitle">{t.rewrittenQueryHeading}</p>
                <button
                  type="button"
                  class="g-btn g-btn-m g-btn-outlined"
                  onClick$={() => {
                    if (rec.optimized_query) {
                      void onCopy$(rec.optimized_query);
                    }
                  }}
                >
                  {t.copyBtn}
                </button>
              </div>
              <pre class="g-code-block ltr-isolate" dir="ltr">
                <code>{rec.optimized_query}</code>
              </pre>
            </div>
          )}
        </div>
      )}
    </section>
  );
});
