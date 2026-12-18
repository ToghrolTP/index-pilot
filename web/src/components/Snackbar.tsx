import { component$, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import type { NoticeState } from '../lib/types';

export interface SnackbarProps {
  t: UiMessages;
  notice: NoticeState | null;
  onDismiss$: PropFunction<() => void>;
}

/**
 * Material 3 Snackbar (m3.material.io/components/snackbar):
 * Uses `inverse-surface`, `inverse-on-surface`, `inverse-primary` action button,
 * `extra-small` (4px) shape, and elevation level 3.
 */
export const Snackbar = component$<SnackbarProps>(({ t, notice, onDismiss$ }) => {
  if (!notice || notice.tone === 'danger') {
    return null;
  }

  return (
    <div class="m3-snackbar-host" role="status" aria-live="polite">
      <div class="m3-snackbar">
        <md-elevation />
        <span class="m3-snackbar-text md-typescale-body-medium">{notice.message}</span>
        <md-text-button class="m3-snackbar-action" onClick$={() => onDismiss$()}>
          {t.dismissNotice}
        </md-text-button>
      </div>
    </div>
  );
});
