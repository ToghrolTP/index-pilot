import { $, component$, sync$, useSignal, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';

export interface SqlEditorProps {
  t: UiMessages;
  sql: string;
  busyAction: string;
  hasAnalysis: boolean;
  canBenchmark: boolean;
  onSqlChange$: PropFunction<(nextSql: string) => void>;
  onCopySql$: PropFunction<(text: string) => void>;
  onAnalyze$: PropFunction<() => void>;
  onBenchmark$: PropFunction<() => void>;
  onExport$: PropFunction<() => void>;
}

export const SqlEditor = component$<SqlEditorProps>((props) => {
  const { t, sql, busyAction, hasAnalysis, canBenchmark } = props;
  const isBusy = busyAction !== 'idle';
  const copied = useSignal(false);
  const lineCount = Math.max(1, sql.split('\n').length);

  return (
    <section class="ring-island" aria-labelledby="sql-editor-heading">
      {isBusy && (
        <div class="ring-progress is-global" aria-hidden="true">
          <div class="ring-progress-line is-indeterminate" />
        </div>
      )}

      <div class="ring-island-header">
        <div class="app-row">
          <h2 id="sql-editor-heading" class="ring-h2">
            {t.sqlEditorHeading}
          </h2>
          <span class="ring-tag ring-tag-outline ring-mono ring-ltr">{t.shortcutAnalyze}</span>
        </div>

        <div class="app-row">
          <button
            type="button"
            class="ring-btn"
            disabled={isBusy || !hasAnalysis}
            onClick$={() => props.onExport$()}
          >
            {busyAction === 'exporting' ? t.exportingBtn : t.exportBtn}
          </button>
          <button
            type="button"
            class="ring-btn"
            disabled={isBusy || !canBenchmark}
            onClick$={() => props.onBenchmark$()}
          >
            {busyAction === 'benchmarking' ? t.benchmarkingBtn : t.benchmarkBtn}
          </button>
          <button
            type="button"
            class="ring-btn ring-btn-primary"
            disabled={isBusy || sql.trim().length === 0}
            onClick$={() => props.onAnalyze$()}
          >
            {busyAction === 'analyzing' ? t.analyzingBtn : t.analyzeBtn}
          </button>
        </div>
      </div>

      <div class="ring-island-content">
        <textarea
          class="ring-input sql-editor"
          aria-labelledby="sql-editor-heading"
          dir="ltr"
          spellcheck={false}
          value={sql}
          onInput$={(_, el) => props.onSqlChange$(el.value)}
          onKeyDown$={[
            sync$((ev: KeyboardEvent) => {
              if (ev.key === 'Tab' || ((ev.ctrlKey || ev.metaKey) && ev.key === 'Enter')) {
                ev.preventDefault();
              }
            }),
            $((ev: KeyboardEvent, el: HTMLTextAreaElement) => {
              if ((ev.ctrlKey || ev.metaKey) && ev.key === 'Enter') {
                if (!isBusy && el.value.trim().length > 0) {
                  void props.onAnalyze$();
                }
                return;
              }
              if (ev.key === 'Tab') {
                const start = el.selectionStart ?? el.value.length;
                const end = el.selectionEnd ?? el.value.length;
                const next = `${el.value.slice(0, start)}  ${el.value.slice(end)}`;
                el.value = next;
                void props.onSqlChange$(next).then(() => {
                  el.selectionStart = start + 2;
                  el.selectionEnd = start + 2;
                });
              }
            }),
          ]}
        />

        <div class="editor-meta ring-text-small ring-muted">
          <span>
            {lineCount} {t.linesUnit} / {sql.length} {t.charsUnit}
          </span>
          <button
            type="button"
            class="ring-btn ring-btn-s"
            disabled={sql.trim().length === 0}
            onClick$={async () => {
              await props.onCopySql$(sql);
              copied.value = true;
              setTimeout(() => {
                copied.value = false;
              }, 1500);
            }}
          >
            {copied.value ? t.copiedShort : t.copyBtn}
          </button>
        </div>
      </div>
    </section>
  );
});
