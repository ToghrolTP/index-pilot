import { component$, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import type { HealthResponse, Lang } from '../lib/types';

export interface TopBarProps {
  lang: Lang;
  t: UiMessages;
  health: HealthResponse | null;
  optimizerIndexCount: number;
  busyAction: string;
  onToggleLang$: PropFunction<(nextLang: Lang) => void>;
  onRefreshHealth$: PropFunction<() => void>;
  onSeed$: PropFunction<() => void>;
  onRollback$: PropFunction<() => void>;
}

export const TopBar = component$<TopBarProps>((props) => {
  const {
    lang,
    t,
    health,
    optimizerIndexCount,
    busyAction,
    onToggleLang$,
    onRefreshHealth$,
    onSeed$,
    onRollback$,
  } = props;
  const isBusy = busyAction !== 'idle';
  const dbUp = health?.db_connected ?? false;

  return (
    <header class="g-topbar">
      <div class="g-brand">
        <div class="g-brand-mark" aria-hidden="true">
          IP
        </div>
        <div>
          <h1 class="g-brand-title">{t.appTitle}</h1>
          <p class="g-brand-subtitle">{t.appSubtitle}</p>
        </div>
      </div>

      <div class="g-topbar-group">
        <button
          type="button"
          class="g-label-kv g-label-kv-btn"
          title={t.dbRefreshHint}
          onClick$={() => onRefreshHealth$()}
        >
          <span class="g-label-k">{t.dbLabel}</span>
          <span
            class={`g-label-v ${dbUp ? 'g-label-positive' : 'g-label-danger'}`}
          >
            {dbUp ? t.dbConnected : t.dbDisconnected}
          </span>
        </button>

        <div class="g-label-kv">
          <span class="g-label-k">{t.llmLabel}</span>
          <span class="g-label-v g-label-info ltr-isolate mono">
            {health?.llm_status ?? '—'}
          </span>
        </div>
      </div>

      <div class="g-topbar-group">
        <button
          type="button"
          class="g-btn g-btn-m g-btn-normal"
          disabled={isBusy}
          onClick$={() => onSeed$()}
        >
          {busyAction === 'seeding' ? t.seedingDb : t.seedDb}
        </button>

        <button
          type="button"
          class="g-btn g-btn-m g-btn-outlined"
          disabled={isBusy}
          onClick$={() => onRollback$()}
        >
          <span>{busyAction === 'rolling_back' ? t.rollingBack : t.rollback}</span>
          {optimizerIndexCount > 0 && (
            <span class="g-label g-label-info tabular-nums">{optimizerIndexCount}</span>
          )}
        </button>

        <div class="g-segmented" role="group" aria-label="Language switch">
          <button
            type="button"
            class={`g-segmented-btn ${lang === 'fa' ? 'is-active' : ''}`}
            aria-pressed={lang === 'fa'}
            onClick$={() => onToggleLang$('fa')}
          >
            فارسی
          </button>
          <button
            type="button"
            class={`g-segmented-btn ${lang === 'en' ? 'is-active' : ''}`}
            aria-pressed={lang === 'en'}
            onClick$={() => onToggleLang$('en')}
          >
            EN
          </button>
        </div>
      </div>
    </header>
  );
});
