import { $, component$, sync$, useSignal, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import { Icon } from './Icon';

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
  const {
    t,
    sql,
    busyAction,
    hasAnalysis,
    canBenchmark,
    onSqlChange$,
    onCopySql$,
    onAnalyze$,
    onBenchmark$,
    onExport$,
  } = props;

  const isBusy = busyAction !== 'idle';
  const gutterRef = useSignal<HTMLDivElement>();
  const justCopied = useSignal(false);
  const lineCount = Math.max(1, sql.split('\n').length);
  const charCount = sql.length;
  const lineNumbers = Array.from({ length: lineCount }, (_, idx) => idx + 1).join('\n');

  return (
    <section class="m3-section" aria-labelledby="sql-editor-heading">
      <md-filled-card class="m3-surface-card m3-editor-card">
        <div class="m3-card-progress-slot" aria-hidden={!isBusy}>
          {isBusy && <md-linear-progress indeterminate four-color />}
        </div>

        <div class="m3-card-content">
          <div class="m3-card-header">
            <div class="m3-card-title-group">
              <div class="m3-section-icon" aria-hidden="true">
                <Icon name="code" />
              </div>
              <h2 id="sql-editor-heading" class="m3-card-title md-typescale-title-medium">
                {t.sqlEditorHeading}
              </h2>
              <span class="m3-tonal-pill md-typescale-label-small">{t.sqlReadOnlyBadge}</span>
              <span class="m3-hotkey md-typescale-label-small ltr-isolate">
                {t.shortcutAnalyze}
              </span>
            </div>

            <div class="m3-card-actions">
              <md-outlined-button
                disabled={isBusy || !hasAnalysis}
                onClick$={() => onExport$()}
              >
                <Icon name="file-text" slot="icon" />
                {busyAction === 'exporting' ? t.exportingBtn : t.exportBtn}
              </md-outlined-button>

              <md-filled-tonal-button
                disabled={isBusy || !canBenchmark}
                onClick$={() => onBenchmark$()}
              >
                <Icon name="lightning" slot="icon" />
                {busyAction === 'benchmarking' ? t.benchmarkingBtn : t.benchmarkBtn}
              </md-filled-tonal-button>

              <md-filled-button
                disabled={isBusy || sql.trim().length === 0}
                onClick$={() => onAnalyze$()}
              >
                <Icon name="play" slot="icon" filled />
                {busyAction === 'analyzing' ? t.analyzingBtn : t.analyzeBtn}
              </md-filled-button>
            </div>
          </div>

          <div class="m3-editor-frame">
            <div class="m3-editor-shell">
              <div ref={gutterRef} class="m3-editor-gutter" aria-hidden="true">
                {lineNumbers}
              </div>
              <textarea
                class="m3-editor-textarea"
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

            <div class="m3-editor-footer">
              <div class="m3-inline-cluster md-typescale-label-medium tabular-nums">
                <span>
                  {lineCount} {t.linesUnit}
                </span>
                <span aria-hidden="true">/</span>
                <span>
                  {charCount} {t.charsUnit}
                </span>
              </div>

              <md-text-button
                disabled={sql.trim().length === 0}
                onClick$={async () => {
                  await onCopySql$(sql);
                  justCopied.value = true;
                  setTimeout(() => {
                    justCopied.value = false;
                  }, 1600);
                }}
              >
                <Icon name={justCopied.value ? 'check' : 'copy'} slot="icon" />
                {justCopied.value ? t.copiedShort : t.copySqlBtn}
              </md-text-button>
            </div>
          </div>
        </div>
      </md-filled-card>
    </section>
  );
});
