import { component$, useSignal, useVisibleTask$, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import type { NoticeState, ReportResponse } from '../lib/types';

export interface ReportModalProps {
  t: UiMessages;
  report: ReportResponse | null;
  notice: NoticeState | null;
  onCopy$: PropFunction<(text: string) => void>;
  onDismissNotice$: PropFunction<() => void>;
  onClose$: PropFunction<() => void>;
}

export const ReportModal = component$<ReportModalProps>((props) => {
  const { t, report, notice } = props;
  const dialogRef = useSignal<HTMLDialogElement>();
  const copied = useSignal(false);

  useVisibleTask$(({ track }) => {
    const active = track(() => props.report);
    const dialog = dialogRef.value;
    if (!dialog) return;

    if (active && !dialog.open) {
      dialog.showModal();
    } else if (!active && dialog.open) {
      dialog.close();
    }
  });

  return (
    <dialog
      ref={dialogRef}
      class="ring-dialog"
      aria-labelledby="report-dialog-title"
      onClose$={() => {
        if (props.report) {
          void props.onClose$();
        }
      }}
    >
      <div class="ring-island-header">
        <div class="app-row">
          <h2 id="report-dialog-title" class="ring-h2">
            {t.reportModalTitle}
          </h2>
          {report && <span class="ring-tag ring-tag-main ring-mono ring-ltr">{report.filename}</span>}
        </div>
      </div>

      <div class="ring-dialog-body">
        {notice && (
          <div
            class={`ring-banner app-dialog-banner ${notice.tone === 'danger' ? 'is-error' : 'is-success'}`}
            role="status"
          >
            <span>
              {notice.message}
              {notice.detail && (
                <>
                  {' '}
                  <span class="ring-ltr">({notice.detail})</span>
                </>
              )}
            </span>
            <button type="button" class="ring-btn ring-btn-s" onClick$={() => props.onDismissNotice$()}>
              {t.dismissNotice}
            </button>
          </div>
        )}
        {report && (
          <pre class="ring-code" dir="auto">
            <code>{report.markdown}</code>
          </pre>
        )}
      </div>

      <div class="ring-panel">
        <button type="button" class="ring-btn" onClick$={() => props.onClose$()}>
          {t.closeBtn}
        </button>

        {report && (
          <>
            <button
              type="button"
              class="ring-btn"
              onClick$={async () => {
                await props.onCopy$(report.markdown);
                copied.value = true;
                setTimeout(() => {
                  copied.value = false;
                }, 1500);
              }}
            >
              {copied.value ? t.copiedShort : t.copyBtn}
            </button>

            <button
              type="button"
              class="ring-btn ring-btn-primary"
              autoFocus
              onClick$={() => {
                const blob = new Blob([report.markdown], { type: 'text/markdown;charset=utf-8' });
                const url = URL.createObjectURL(blob);
                const link = document.createElement('a');
                link.href = url;
                link.download = report.filename;
                link.click();
                URL.revokeObjectURL(url);
              }}
            >
              {t.downloadMd}
            </button>
          </>
        )}
      </div>
    </dialog>
  );
});
