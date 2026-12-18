import { component$, useSignal, useVisibleTask$, type PropFunction } from '@builder.io/qwik';
import type { MdDialog } from '@material/web/dialog/dialog.js';
import type { UiMessages } from '../lib/i18n';
import type { NoticeState, ReportResponse } from '../lib/types';
import { Icon } from './Icon';

export interface ReportModalProps {
  t: UiMessages;
  report: ReportResponse | null;
  notice: NoticeState | null;
  onCopy$: PropFunction<(text: string) => void>;
  onDismissNotice$: PropFunction<() => void>;
  onClose$: PropFunction<() => void>;
}

export const ReportModal = component$<ReportModalProps>((props) => {
  const { t, report, notice, onCopy$, onDismissNotice$, onClose$ } = props;
  const dialogRef = useSignal<MdDialog>();
  const justCopied = useSignal(false);

  useVisibleTask$(({ track }) => {
    const activeReport = track(() => props.report);
    const dialog = dialogRef.value;
    if (!dialog) {
      return;
    }

    if (activeReport && !dialog.open) {
      dialog.open = true;
    } else if (!activeReport && dialog.open) {
      dialog.open = false;
    }
  });

  return (
    <md-dialog
      ref={dialogRef}
      class="m3-report-dialog"
      aria-labelledby="report-dialog-title"
      onClosed$={() => {
        if (props.report) {
          void onClose$();
        }
      }}
    >
      <Icon name="file-text" slot="icon" filled />

      <div slot="headline" id="report-dialog-title" class="m3-report-headline">
        <span>{t.reportModalTitle}</span>
        {report && (
          <span class="m3-tonal-pill is-primary md-typescale-label-small ltr-isolate mono">
            {report.filename}
          </span>
        )}
      </div>

      <div slot="content" class="m3-report-content">
        {notice && (
          <div
            class={`m3-banner ${notice.tone === 'danger' ? 'is-error' : 'is-success'}`}
            role="status"
          >
            <span class="md-typescale-body-medium">{notice.message}</span>
            <md-text-button onClick$={() => onDismissNotice$()}>
              {t.dismissNotice}
            </md-text-button>
          </div>
        )}

        {report && (
          <pre class="m3-code-block m3-markdown-pre" dir="auto">
            <code>{report.markdown}</code>
          </pre>
        )}
      </div>

      <div slot="actions" class="m3-dialog-actions-end">
        <md-text-button onClick$={() => onClose$()}>
          <Icon name="x" slot="icon" />
          {t.closeBtn}
        </md-text-button>

        {report && (
          <>
            <md-filled-tonal-button
              onClick$={async () => {
                await onCopy$(report.markdown);
                justCopied.value = true;
                setTimeout(() => {
                  justCopied.value = false;
                }, 1600);
              }}
            >
              <Icon name={justCopied.value ? 'check' : 'copy'} slot="icon" />
              {justCopied.value ? t.copiedShort : t.copyBtn}
            </md-filled-tonal-button>

            <md-filled-button
              autofocus
              onClick$={() => {
                const blob = new Blob([report.markdown], {
                  type: 'text/markdown;charset=utf-8',
                });
                const url = URL.createObjectURL(blob);
                const link = document.createElement('a');
                link.href = url;
                link.download = report.filename;
                document.body.appendChild(link);
                link.click();
                document.body.removeChild(link);
                URL.revokeObjectURL(url);
              }}
            >
              <Icon name="download-simple" slot="icon" />
              {t.downloadMd}
            </md-filled-button>
          </>
        )}
      </div>
    </md-dialog>
  );
});
