import { component$, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import type { HealthResponse, Lang } from '../lib/types';
import { Icon } from './Icon';

export interface TopBarProps {
  lang: Lang;
  t: UiMessages;
  health: HealthResponse | null;
  optimizerIndexCount: number;
  busyAction: string;
  renderedScheme: 'light' | 'dark';
  scrolled: boolean;
  onToggleLang$: PropFunction<(nextLang: Lang) => void>;
  onToggleTheme$: PropFunction<() => void>;
  onOpenThemeStudio$: PropFunction<() => void>;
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
    renderedScheme,
    scrolled,
    onToggleLang$,
    onToggleTheme$,
    onOpenThemeStudio$,
    onRefreshHealth$,
    onSeed$,
    onRollback$,
  } = props;
  const isBusy = busyAction !== 'idle';
  const dbUp = health?.db_connected ?? false;
  const themeLabel = renderedScheme === 'dark' ? t.toggleThemeToLight : t.toggleThemeToDark;

  return (
    <header class={`m3-top-app-bar ${scrolled ? 'is-scrolled' : ''}`}>
      <div class="m3-top-app-bar-inner">
        <div class="m3-top-app-bar-start">
          <div class="m3-brand">
            <div class="m3-brand-mark" aria-hidden="true">
              <Icon name="database" filled />
            </div>
            <div class="m3-brand-text">
              <h1 class="m3-brand-title md-typescale-title-large">{t.appTitle}</h1>
              <p class="m3-brand-subtitle md-typescale-body-small">{t.appSubtitle}</p>
            </div>
          </div>

          <md-chip-set class="m3-status-chips">
            <md-assist-chip
              label={
                lang === 'fa'
                  ? `${dbUp ? t.dbConnected : t.dbDisconnected} · ${t.dbLabel}`
                  : `${t.dbLabel}: ${dbUp ? t.dbConnected : t.dbDisconnected}`
              }
              title={t.dbRefreshHint}
              class={`m3-db-chip ${dbUp ? 'is-up' : 'is-down'}`}
              onClick$={() => onRefreshHealth$()}
            >
              <span
                slot="icon"
                class={`m3-status-dot ${dbUp ? 'is-up' : 'is-down'}`}
                aria-hidden="true"
              />
            </md-assist-chip>

            <span class="m3-tonal-pill m3-llm-pill md-typescale-label-medium ltr-isolate mono">
              {t.llmLabel}: {health?.llm_status ?? t.noDataPlaceholder}
            </span>
          </md-chip-set>
        </div>

        <div class="m3-top-app-bar-end">
          <div class="m3-action-group m3-db-actions">
            <md-filled-tonal-button
              disabled={isBusy}
              onClick$={() => onSeed$()}
            >
              <Icon name="sparkle" slot="icon" />
              {busyAction === 'seeding' ? t.seedingDb : t.seedDb}
            </md-filled-tonal-button>

            <div class="m3-badged-wrap">
              <md-outlined-button
                disabled={isBusy}
                onClick$={() => onRollback$()}
              >
                <Icon name="arrow-counter-clockwise" slot="icon" />
                {busyAction === 'rolling_back' ? t.rollingBack : t.rollback}
              </md-outlined-button>
              {optimizerIndexCount > 0 && (
                <md-badge class="m3-btn-badge" value={String(optimizerIndexCount)} />
              )}
            </div>
          </div>

          <div class="m3-action-group">
            <md-icon-button
              title={t.themeStudioBtn}
              aria-label={t.themeStudioBtn}
              onClick$={() => onOpenThemeStudio$()}
            >
              <Icon name="palette" />
            </md-icon-button>

            <md-icon-button
              title={themeLabel}
              aria-label={themeLabel}
              onClick$={() => onToggleTheme$()}
            >
              <Icon name={renderedScheme === 'dark' ? 'sun' : 'moon'} />
            </md-icon-button>

            <div class="m3-segmented-btn-group" role="group" aria-label="Language">
              <button
                type="button"
                class={`m3-segmented-item md-typescale-label-large ${lang === 'fa' ? 'is-selected' : ''}`}
                aria-pressed={lang === 'fa'}
                onClick$={() => onToggleLang$('fa')}
              >
                <md-ripple />
                <md-focus-ring inward />
                {lang === 'fa' && <Icon name="check" class="m3-seg-check" />}
                <span>فارسی</span>
              </button>
              <button
                type="button"
                class={`m3-segmented-item md-typescale-label-large ${lang === 'en' ? 'is-selected' : ''}`}
                aria-pressed={lang === 'en'}
                onClick$={() => onToggleLang$('en')}
              >
                <md-ripple />
                <md-focus-ring inward />
                {lang === 'en' && <Icon name="check" class="m3-seg-check" />}
                <span>EN</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </header>
  );
});
