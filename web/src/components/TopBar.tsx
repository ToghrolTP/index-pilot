import { component$, type PropFunction } from '@builder.io/qwik';
import type { UiMessages } from '../lib/i18n';
import type { HealthResponse, Lang } from '../lib/types';

export type ThemeChoice = 'gruvbox' | 'ring-light' | 'ring-dark';

export interface TopBarProps {
  lang: Lang;
  t: UiMessages;
  health: HealthResponse | null;
  optimizerIndexCount: number;
  busyAction: string;
  theme: ThemeChoice;
  onToggleLang$: PropFunction<(nextLang: Lang) => void>;
  onSelectTheme$: PropFunction<(nextTheme: ThemeChoice) => void>;
  onRefreshHealth$: PropFunction<() => void>;
  onSeed$: PropFunction<() => void>;
  onRollback$: PropFunction<() => void>;
}

export const TopBar = component$<TopBarProps>((props) => {
  const { t, lang, health, optimizerIndexCount, busyAction, theme } = props;
  const isBusy = busyAction !== 'idle';
  const dbUp = health?.db_connected ?? false;

  return (
    <header class="ring-header">
      <div class="app-header-inner">
        <div class="app-header-main">
        <div class="app-brand">
          <div class="app-logo" aria-hidden="true">
            IP
          </div>
          <div>
            <h1 class="ring-h1">{t.appTitle}</h1>
            <p class="app-subtitle">{t.appSubtitle}</p>
          </div>
        </div>

        <div class="app-header-status">
          <button
            type="button"
            class={`ring-tag ring-tag-interactive ${dbUp ? 'ring-tag-success' : 'ring-tag-error'}`}
            title={t.dbRefreshHint}
            onClick$={() => props.onRefreshHealth$()}
          >
            <span class={`app-status-dot ${dbUp ? 'is-up' : ''}`} aria-hidden="true" />
            <span>
              {dbUp ? t.dbConnected : t.dbDisconnected} · <span class="ring-ltr">{t.dbLabel}</span>
            </span>
          </button>

          <span
            class="ring-tag ring-tag-outline ring-mono ring-ltr"
            title={health?.llm_provider ? `LLM provider: ${health.llm_provider}` : undefined}
          >
            {t.llmLabel}: {health?.llm_status ?? t.noData}
          </span>
        </div>
      </div>

      <div class="app-header-controls">
        <div class="ring-header-group app-header-actions">
          <button type="button" class="ring-btn" disabled={isBusy} onClick$={() => props.onSeed$()}>
            {busyAction === 'seeding' ? t.seedingDb : t.seedDb}
          </button>

          <button
            type="button"
            class="ring-btn ring-btn-danger"
            disabled={isBusy}
            onClick$={() => props.onRollback$()}
          >
            {busyAction === 'rolling_back' ? t.rollingBack : t.rollback}
            {optimizerIndexCount > 0 && ` (${optimizerIndexCount})`}
          </button>
        </div>

        <span class="app-header-divider" aria-hidden="true" />

        <div class="ring-header-group app-header-prefs">
          <div class="ring-btn-group" role="group" aria-label={t.themeGroupLabel}>
            <button
              type="button"
              class={theme === 'gruvbox' ? 'is-active' : ''}
              aria-pressed={theme === 'gruvbox'}
              onClick$={() => props.onSelectTheme$('gruvbox')}
            >
              {t.themeGruvbox}
            </button>
            <button
              type="button"
              class={theme === 'ring-light' ? 'is-active' : ''}
              aria-pressed={theme === 'ring-light'}
              onClick$={() => props.onSelectTheme$('ring-light')}
            >
              {t.themeRingLight}
            </button>
            <button
              type="button"
              class={theme === 'ring-dark' ? 'is-active' : ''}
              aria-pressed={theme === 'ring-dark'}
              onClick$={() => props.onSelectTheme$('ring-dark')}
            >
              {t.themeRingDark}
            </button>
          </div>

          <div class="ring-btn-group" role="group" aria-label="Language">
            <button
              type="button"
              class={lang === 'fa' ? 'is-active' : ''}
              aria-pressed={lang === 'fa'}
              onClick$={() => props.onToggleLang$('fa')}
            >
              فارسی
            </button>
            <button
              type="button"
              class={lang === 'en' ? 'is-active' : ''}
              aria-pressed={lang === 'en'}
              onClick$={() => props.onToggleLang$('en')}
            >
              EN
            </button>
          </div>
        </div>
      </div>
      </div>
    </header>
  );
});
