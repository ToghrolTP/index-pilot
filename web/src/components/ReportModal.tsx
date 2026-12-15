import { component$, useVisibleTask$, type PropFunction } from '@builder.io/qwik';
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
  const { t, report, notice, onCopy$, onDismissNotice$, onClose$ } = props;

  useVisibleTask$(({ track, cleanup }) => {
    const activeReport = track(() => props.report);
    if (!activeReport) {
      return;
    }

    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape') {
        void onClose$();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    cleanup(() => window.removeEventListener('keydown', onKeyDown));
  });

  if (!report) {
    return null;
  }

  return (
    <div
      class="g-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label={t.reportModalTitle}
      onClick$={(ev, el) => {
        if (ev.target === el) {
          void onClose$();
        }
      }}
    >
      <div class="g-modal">
        <div class="g-card-header" style="margin-bottom: 0;">
          <div class="g-topbar-group">
            <h2 class="g-card-title">{t.reportModalTitle}</h2>
            <span class="g-label g-label-info ltr-isolate mono">{report.filename}</span>
          </div>

          <div class="g-topbar-group">
            <button
              type="button"
              class="g-btn g-btn-m g-btn-normal"
              onClick$={() => onCopy$(report.markdown)}
            >
              {t.copyBtn}
            </button>

            <button
              type="button"
              class="g-btn g-btn-m g-btn-action"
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
              {t.downloadMd}
            </button>

            <button
              type="button"
              class="g-btn g-btn-m g-btn-outlined"
              onClick$={() => onClose$()}
            >
              {t.closeBtn}
            </button>
          </div>
        </div>

        {notice && (
          <div class={`g-alert g-alert-${notice.tone}`} role="status">
            <span>{notice.message}</span>
            <button
              type="button"
              class="g-btn g-btn-m g-btn-outlined"
              onClick$={() => onDismissNotice$()}
            >
              {t.dismissNotice}
            </button>
          </div>
        )}

        <div class="g-modal-body">
          <pre class="g-code-block" style="white-space: pre-wrap;">
            <code>{report.markdown}</code>
          </pre>
        </div>
      </div>
    </div>
  );
});
