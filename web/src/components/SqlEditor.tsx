import { $, component$, sync$, useSignal, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';

export interface SqlEditorProps {
  t: UiMessages;
  sql: string;
  busyAction: string;
  hasAnalysis: boolean;
  canBenchmark: boolean;
  onSqlChange$: PropFunction<(nextSql: string) => void>;
  onAnalyze$: PropFunction<() => void>;
  onBenchmark$: PropFunction<() => void>;
  onExport$: PropFunction<() => void>;
}

export const SqlEditor = component$<SqlEditorProps>((props) => {
  const {
    t,
    sql,
    busyAction,
    hasAnalysis,
    canBenchmark,
    onSqlChange$,
    onAnalyze$,
    onBenchmark$,
    onExport$,
  } = props;

  const isBusy = busyAction !== 'idle';
  const gutterRef = useSignal<HTMLDivElement>();
  const lineCount = Math.max(1, sql.split('\n').length);
  const lineNumbers = Array.from({ length: lineCount }, (_, idx) => idx + 1).join('\n');

  return (
    <section class="g-card">
      <div class="g-card-header">
        <div class="g-topbar-group">
          <h2 id="sql-editor-heading" class="g-card-title">{t.sqlEditorHeading}</h2>
          <span class="g-hotkey ltr-isolate">{t.shortcutAnalyze}</span>
        </div>

        <div class="g-topbar-group">
          <button
            type="button"
            class="g-btn g-btn-m g-btn-outlined"
            disabled={isBusy || !hasAnalysis}
            onClick$={() => onExport$()}
          >
            {busyAction === 'exporting' ? t.exportingBtn : t.exportBtn}
          </button>

          <button
            type="button"
            class="g-btn g-btn-m g-btn-normal"
            disabled={isBusy || !canBenchmark}
            onClick$={() => onBenchmark$()}
          >
            {busyAction === 'benchmarking' ? t.benchmarkingBtn : t.benchmarkBtn}
          </button>

          <button
            type="button"
            class="g-btn g-btn-l g-btn-action"
            disabled={isBusy || sql.trim().length === 0}
            onClick$={() => onAnalyze$()}
          >
            {busyAction === 'analyzing' ? t.analyzingBtn : t.analyzeBtn}
          </button>
        </div>
      </div>

      <div class="g-editor-shell">
        <div ref={gutterRef} class="g-editor-gutter" aria-hidden="true">
          {lineNumbers}
        </div>
        <textarea
          class="g-editor-textarea"
          aria-labelledby="sql-editor-heading"
          dir="ltr"
          spellcheck={false}
          value={sql}
          onScroll$={(_, el) => {
            if (gutterRef.value) {
              gutterRef.value.scrollTop = el.scrollTop;
            }
          }}
          onInput$={(_, el) => onSqlChange$(el.value)}
          onKeyDown$={[
            sync$((ev: KeyboardEvent) => {
              if (ev.key === 'Tab' || ((ev.ctrlKey || ev.metaKey) && ev.key === 'Enter')) {
                ev.preventDefault();
              }
            }),
            $((ev: KeyboardEvent, el: HTMLTextAreaElement) => {
              if ((ev.ctrlKey || ev.metaKey) && ev.key === 'Enter') {
                if (!isBusy && el.value.trim().length > 0) {
                  void onAnalyze$();
                }
                return;
              }
              if (ev.key === 'Tab') {
                const start = el.selectionStart ?? el.value.length;
                const end = el.selectionEnd ?? el.value.length;
                const next = `${el.value.slice(0, start)}  ${el.value.slice(end)}`;
                el.value = next;
                void onSqlChange$(next).then(() => {
                  requestAnimationFrame(() => {
                    el.selectionStart = start + 2;
                    el.selectionEnd = start + 2;
                  });
                });
              }
            }),
          ]}
        />
      </div>
    </section>
  );
});
