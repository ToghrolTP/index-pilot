import { $, component$, useSignal, useStore, useVisibleTask$ } from '@builder.io/qwik';
import { AnalysisPanel } from './components/AnalysisPanel';
import { BenchmarkPanel } from './components/BenchmarkPanel';
import { Icon } from './components/Icon';
import { NavigationShell, type NavDestination } from './components/NavigationShell';
import { ReportModal } from './components/ReportModal';
import { Sidebar } from './components/Sidebar';
import { Snackbar } from './components/Snackbar';
import { SqlEditor } from './components/SqlEditor';
import { ThemeDialog } from './components/ThemeDialog';
import { TopBar } from './components/TopBar';
import { createApiClient } from './lib/api';
import { formatCompactRows } from './lib/format';
import { MESSAGES, dirForLang, formatApiError } from './lib/i18n';
import {
  DEFAULT_M3_THEME,
  LEGACY_SCHEME_STORAGE_KEY,
  M3_THEME_STORAGE_KEY,
  applyM3ThemeToDocument,
  loadStoredM3Theme,
  resolveIsDark,
  saveM3Theme,
  type M3ThemeConfig,
} from './lib/m3-theme';
import { runViewTransition } from './lib/transitions';
import type {
  AnalysisResult,
  BenchmarkReport,
  HealthResponse,
  Lang,
  NoticeState,
  PresetQuery,
  ReportResponse,
  SchemaContext,
} from './lib/types';

type BusyAction =
  | 'idle'
  | 'analyzing'
  | 'benchmarking'
  | 'rolling_back'
  | 'seeding'
  | 'exporting';

interface AppState {
  lang: Lang;
  m3Theme: M3ThemeConfig;
  renderedScheme: 'light' | 'dark';
  themeStudioOpen: boolean;
  scrolled: boolean;
  activeDestination: NavDestination;
  sidebarTab: 'presets' | 'schema';
  busyAction: BusyAction;
  health: HealthResponse | null;
  presets: PresetQuery[];
  selectedPresetId: string | null;
  schema: SchemaContext | null;
  sql: string;
  analysis: AnalysisResult | null;
  benchmark: BenchmarkReport | null;
  reportModal: ReportResponse | null;
  notice: NoticeState | null;
  modalNotice: NoticeState | null;
}

const LANG_STORAGE_KEY = 'index-pilot-lang';
const api = createApiClient();

function applyDocumentLang(lang: Lang): void {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = lang;
    document.documentElement.dir = dirForLang(lang);
  }
}

export const App = component$(() => {
  const scrollSentinelRef = useSignal<HTMLDivElement>();

  const state = useStore<AppState>({
    lang: 'fa',
    m3Theme: { ...DEFAULT_M3_THEME },
    renderedScheme: 'light',
    themeStudioOpen: false,
    scrolled: false,
    activeDestination: 'workbench',
    sidebarTab: 'presets',
    busyAction: 'idle',
    health: null,
    presets: [],
    selectedPresetId: null,
    schema: null,
    sql: '',
    analysis: null,
    benchmark: null,
    reportModal: null,
    notice: null,
    modalNotice: null,
  });

  useVisibleTask$(async ({ cleanup }) => {
    try {
      const savedLang = window.localStorage.getItem(LANG_STORAGE_KEY);
      if (savedLang === 'en' || savedLang === 'fa') {
        state.lang = savedLang;
      }
    } catch {
      // Ignore storage failures in restricted browser contexts.
    }
    applyDocumentLang(state.lang);

    const loadedTheme = loadStoredM3Theme();
    state.m3Theme = loadedTheme;
    state.renderedScheme = applyM3ThemeToDocument(loadedTheme) ? 'dark' : 'light';

    const mql = window.matchMedia?.('(prefers-color-scheme: dark)');
    const syncSystemScheme = () => {
      if (state.m3Theme.mode === 'system') {
        state.renderedScheme = applyM3ThemeToDocument(state.m3Theme) ? 'dark' : 'light';
      }
    };
    const onStorage = (ev: StorageEvent) => {
      if (ev.key === M3_THEME_STORAGE_KEY || ev.key === LEGACY_SCHEME_STORAGE_KEY) {
        const nextTheme = loadStoredM3Theme();
        state.m3Theme = nextTheme;
        state.renderedScheme = applyM3ThemeToDocument(nextTheme) ? 'dark' : 'light';
      }
    };
    mql?.addEventListener?.('change', syncSystemScheme);
    window.addEventListener('storage', onStorage);

    let observer: IntersectionObserver | undefined;
    if (scrollSentinelRef.value && typeof IntersectionObserver !== 'undefined') {
      observer = new IntersectionObserver(
        (entries) => {
          const entry = entries[0];
          state.scrolled = !entry.isIntersecting;
        },
        { threshold: 0 },
      );
      observer.observe(scrollSentinelRef.value);
    }

    cleanup(() => {
      mql?.removeEventListener?.('change', syncSystemScheme);
      window.removeEventListener('storage', onStorage);
      observer?.disconnect();
    });

    const [healthRes, presetsRes, schemaRes] = await Promise.allSettled([
      api.getHealth(),
      api.getPresets(),
      api.getSchema(),
    ]);

    if (healthRes.status === 'fulfilled') {
      state.health = healthRes.value;
    } else {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, healthRes.reason),
      };
    }

    if (presetsRes.status === 'fulfilled') {
      state.presets = presetsRes.value;
      if (presetsRes.value.length > 0 && state.sql.trim().length === 0) {
        state.selectedPresetId = presetsRes.value[0].id;
        state.sql = presetsRes.value[0].sql;
      }
    }

    if (schemaRes.status === 'fulfilled') {
      state.schema = schemaRes.value;
    }
  });

  // Auto-dismiss transient Snackbar notices after 5 seconds.
  useVisibleTask$(({ track, cleanup }) => {
    const notice = track(() => state.notice);
    if (!notice || notice.tone === 'danger') {
      return;
    }
    const timer = window.setTimeout(() => {
      state.notice = null;
    }, 5200);
    cleanup(() => window.clearTimeout(timer));
  });

  const refreshHealthAndSchema = $(async (surfaceErrors = false) => {
    if (surfaceErrors) {
      state.notice = null;
    }
    const [healthRes, schemaRes] = await Promise.allSettled([
      api.getHealth(),
      api.getSchema(),
    ]);

    if (healthRes.status === 'rejected') {
      state.health = null;
      state.schema = null;
      if (surfaceErrors) {
        state.notice = {
          tone: 'danger',
          message: formatApiError(state.lang, healthRes.reason),
        };
      }
      return;
    }

    state.health = healthRes.value;
    if (!healthRes.value.db_connected) {
      state.schema = null;
    }

    if (schemaRes.status === 'fulfilled') {
      if (healthRes.value.db_connected) {
        state.schema = schemaRes.value;
      }
    } else {
      state.schema = null;
      if (surfaceErrors) {
        state.notice = {
          tone: 'danger',
          message: formatApiError(state.lang, schemaRes.reason),
        };
      }
    }
  });

  const handleManualRefresh = $(() => refreshHealthAndSchema(true));

  const handleUpdateM3Theme = $((patch: Partial<M3ThemeConfig>) => {
    const next: M3ThemeConfig = {
      ...state.m3Theme,
      ...patch,
    };
    state.m3Theme = next;
    saveM3Theme(next);
    state.renderedScheme = applyM3ThemeToDocument(next) ? 'dark' : 'light';
  });

  const handleResetM3Theme = $(() => {
    const next = { ...DEFAULT_M3_THEME };
    state.m3Theme = next;
    saveM3Theme(next);
    state.renderedScheme = applyM3ThemeToDocument(next) ? 'dark' : 'light';
  });

  const handleQuickToggleTheme = $(() => {
    const isCurrentlyDark = resolveIsDark(state.m3Theme.mode);
    const nextMode = isCurrentlyDark ? 'light' : 'dark';
    void handleUpdateM3Theme({ mode: nextMode });
  });

  const handleToggleLang = $((nextLang: Lang) => {
    if (state.lang === nextLang) {
      return;
    }
    void runViewTransition(() => {
      state.lang = nextLang;
      applyDocumentLang(nextLang);
    });
    try {
      window.localStorage.setItem(LANG_STORAGE_KEY, nextLang);
    } catch {
      // Ignore storage errors.
    }
  });

  const handleNavigate = $((dest: NavDestination) => {
    void runViewTransition(() => {
      state.activeDestination = dest;
      if (dest === 'presets' || dest === 'schema') {
        state.sidebarTab = dest;
      }
    });
  });

  const handleSidebarTabChange = $((next: 'presets' | 'schema') => {
    void runViewTransition(() => {
      state.sidebarTab = next;
      if (state.activeDestination !== 'workbench') {
        state.activeDestination = next;
      }
    });
  });

  const handleSelectPreset = $((presetId: string) => {
    if (state.busyAction !== 'idle') {
      return;
    }
    const found = state.presets.find((p) => p.id === presetId);
    if (!found) {
      return;
    }
    void runViewTransition(() => {
      state.selectedPresetId = found.id;
      state.sql = found.sql;
      state.analysis = null;
      state.benchmark = null;
      state.notice = null;
      // On Compact/Medium/Expanded screens, bring the user straight back to the editor.
      state.activeDestination = 'workbench';
    });
  });

  const handleAnalyze = $(async () => {
    if (state.busyAction !== 'idle' || state.sql.trim().length === 0) {
      return;
    }
    await runViewTransition(() => {
      state.activeDestination = 'workbench';
      state.busyAction = 'analyzing';
      state.notice = null;
      state.analysis = null;
      state.benchmark = null;
    });
    try {
      const result = await api.analyze({ sql: state.sql, lang: state.lang });
      await runViewTransition(() => {
        state.analysis = result;
        state.busyAction = 'idle';
      });
    } catch (err) {
      await runViewTransition(() => {
        state.notice = {
          tone: 'danger',
          message: formatApiError(state.lang, err),
        };
        state.busyAction = 'idle';
      });
    }
  });

  const handleBenchmark = $(async () => {
    if (
      state.busyAction !== 'idle' ||
      !state.analysis ||
      state.analysis.recommendation.suggested_indexes.length === 0
    ) {
      return;
    }
    state.busyAction = 'benchmarking';
    state.notice = null;
    try {
      const report = await api.benchmark({
        sql: state.analysis.query,
        indexes: state.analysis.recommendation.suggested_indexes,
        optimized_query: state.analysis.recommendation.optimized_query,
      });
      await runViewTransition(() => {
        state.benchmark = report;
        state.busyAction = 'idle';
      });
      await refreshHealthAndSchema();
    } catch (err) {
      await runViewTransition(() => {
        state.notice = {
          tone: 'danger',
          message: formatApiError(state.lang, err),
        };
        state.busyAction = 'idle';
      });
    }
  });

  const handleRollback = $(async () => {
    if (state.busyAction !== 'idle') {
      return;
    }
    state.busyAction = 'rolling_back';
    state.notice = null;
    try {
      const res = await api.rollback();
      await refreshHealthAndSchema();
      const t = MESSAGES[state.lang];
      state.notice = {
        tone: res.dropped_indexes.length > 0 ? 'positive' : 'info',
        message:
          res.dropped_indexes.length > 0
            ? `${t.rollbackSuccessPrefix}: ${res.dropped_indexes.join(', ')}`
            : t.rollbackSuccessEmpty,
      };
      state.busyAction = 'idle';
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
      state.busyAction = 'idle';
    }
  });

  const handleSeed = $(async () => {
    if (state.busyAction !== 'idle') {
      return;
    }
    state.busyAction = 'seeding';
    state.notice = null;
    try {
      const stats = await api.seed();
      await refreshHealthAndSchema();
      const t = MESSAGES[state.lang];
      state.notice = {
        tone: 'positive',
        message: `${t.seedSuccessPrefix} (${stats.total_rows.toLocaleString()} ${t.rowsUnit}, ${stats.elapsed_ms} ms).`,
      };
      state.busyAction = 'idle';
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
      state.busyAction = 'idle';
    }
  });

  const handleExportReport = $(async () => {
    if (state.busyAction !== 'idle' || !state.analysis) {
      return;
    }
    state.busyAction = 'exporting';
    state.notice = null;
    state.modalNotice = null;
    try {
      state.reportModal = await api.exportReport({
        analysis: state.analysis,
        benchmark: state.benchmark,
        lang: state.lang,
      });
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
    } finally {
      state.busyAction = 'idle';
    }
  });

  const handleCopy = $(async (text: string, target: 'main' | 'modal' = 'main') => {
    let nextNotice: NoticeState;
    try {
      await window.navigator.clipboard.writeText(text);
      const t = MESSAGES[state.lang];
      nextNotice = { tone: 'positive', message: t.copiedNotice };
    } catch {
      const t = MESSAGES[state.lang];
      nextNotice = {
        tone: 'danger',
        message: `${t.errorPrefix}: ${t.clipboardUnavailable}`,
      };
    }

    if (target === 'modal') {
      state.modalNotice = nextNotice;
    } else {
      state.notice = nextNotice;
    }
  });

  const t = MESSAGES[state.lang];
  const tables = state.schema?.tables ?? [];
  const totalEstimatedRows = tables.reduce((sum, tbl) => sum + Math.max(0, tbl.estimated_rows), 0);
  const optimizerIndexCount = tables.reduce(
    (sum, tbl) => sum + tbl.indexes.filter((idx) => idx.is_optimizer_managed).length,
    0,
  );
  const canBenchmark = Boolean(
    state.analysis && state.analysis.recommendation.suggested_indexes.length > 0,
  );
  const showEmptyBench = state.analysis === null && state.busyAction !== 'analyzing';

  return (
    <div class="m3-app-root" data-dest={state.activeDestination}>
      <div ref={scrollSentinelRef} class="m3-scroll-sentinel" aria-hidden="true" />

      <NavigationShell
        t={t}
        activeDestination={state.activeDestination}
        presetCount={state.presets.length}
        tableCount={state.schema ? state.schema.tables.length : 0}
        canAnalyze={state.sql.trim().length > 0}
        isBusy={state.busyAction !== 'idle'}
        onNavigate$={handleNavigate}
        onAnalyze$={handleAnalyze}
        onOpenThemeStudio$={$(() => {
          state.themeStudioOpen = true;
        })}
      />

      <div class="m3-app-column">
        <TopBar
          lang={state.lang}
          t={t}
          health={state.health}
          optimizerIndexCount={optimizerIndexCount}
          busyAction={state.busyAction}
          renderedScheme={state.renderedScheme}
          scrolled={state.scrolled}
          onToggleLang$={handleToggleLang}
          onToggleTheme$={handleQuickToggleTheme}
          onOpenThemeStudio$={$(() => {
            state.themeStudioOpen = true;
          })}
          onRefreshHealth$={handleManualRefresh}
          onSeed$={handleSeed}
          onRollback$={handleRollback}
        />

        <main class="m3-canonical-layout">
          <Sidebar
            t={t}
            activeTab={state.sidebarTab}
            presets={state.presets}
            selectedPresetId={state.selectedPresetId}
            schema={state.schema}
            isBusy={state.busyAction !== 'idle'}
            onTabChange$={handleSidebarTabChange}
            onSelectPreset$={handleSelectPreset}
          />

          <div class="m3-main-pane">
            <SqlEditor
              t={t}
              sql={state.sql}
              busyAction={state.busyAction}
              hasAnalysis={state.analysis !== null}
              canBenchmark={canBenchmark}
              onSqlChange$={$((nextSql: string) => {
                state.sql = nextSql;
              })}
              onCopySql$={$((text: string) => handleCopy(text, 'main'))}
              onAnalyze$={handleAnalyze}
              onBenchmark$={handleBenchmark}
              onExport$={handleExportReport}
            />

            {state.notice && state.notice.tone === 'danger' && (
              <div class="m3-banner is-error" role="alert">
                <Icon name="warning-circle" />
                <span class="md-typescale-body-medium m3-banner-text">{state.notice.message}</span>
                <md-text-button
                  onClick$={() => {
                    state.notice = null;
                  }}
                >
                  {t.dismissNotice}
                </md-text-button>
              </div>
            )}

            <div class="m3-results-stage">
              {showEmptyBench ? (
                <section class="m3-section" aria-labelledby="ready-strip-heading">
                  <md-filled-card class="m3-surface-card m3-ready-card">
                    <div class="m3-card-content">
                      <div class="m3-ready-top">
                        <div class="m3-ready-intro">
                          <div class="m3-section-icon is-primary" aria-hidden="true">
                            <Icon name="sparkle" filled />
                          </div>
                          <div>
                            <h2 id="ready-strip-heading" class="m3-card-title md-typescale-title-medium">
                              {t.emptyBenchTitle}
                            </h2>
                            <p class="m3-ready-body md-typescale-body-medium">
                              {t.emptyBenchBody}
                            </p>
                          </div>
                        </div>

                        {tables.length > 0 ? (
                          <span class="m3-tonal-pill is-success md-typescale-label-medium tabular-nums">
                            <span>{t.readyDatasetSummary}:</span>
                            <span class="mono ltr-isolate">{tables.length}</span>
                            <span>{t.tablesUnit}</span>
                            <span aria-hidden="true">/</span>
                            <span class="mono ltr-isolate">
                              {formatCompactRows(totalEstimatedRows)}
                            </span>
                            <span>{t.rowsUnit}</span>
                          </span>
                        ) : (
                          <md-filled-tonal-button
                            disabled={state.busyAction !== 'idle'}
                            onClick$={handleSeed}
                          >
                            <Icon name="sparkle" slot="icon" />
                            {t.seedDb}
                          </md-filled-tonal-button>
                        )}
                      </div>

                      <div class="m3-workflow-stepper">
                        <span class="m3-step-pill md-typescale-label-large">
                          <Icon name="play" filled />
                          <span>{t.stepAnalyze}</span>
                        </span>
                        <Icon name="caret-right" class="m3-step-arrow m3-flip-rtl" />
                        <span class="m3-step-pill md-typescale-label-large">
                          <Icon name="lightning" filled />
                          <span>{t.stepBenchmark}</span>
                        </span>
                        <Icon name="caret-right" class="m3-step-arrow m3-flip-rtl" />
                        <span class="m3-step-pill md-typescale-label-large">
                          <Icon name="file-text" filled />
                          <span>{t.stepExport}</span>
                        </span>
                      </div>
                    </div>
                  </md-filled-card>
                </section>
              ) : state.benchmark ? (
                <>
                  <BenchmarkPanel
                    t={t}
                    baseline={state.analysis?.baseline ?? null}
                    benchmark={state.benchmark}
                    isLoading={state.busyAction === 'benchmarking'}
                  />
                  <AnalysisPanel
                    lang={state.lang}
                    t={t}
                    analysis={state.analysis}
                    isLoading={state.busyAction === 'analyzing'}
                    onCopy$={handleCopy}
                  />
                </>
              ) : (
                <>
                  <AnalysisPanel
                    lang={state.lang}
                    t={t}
                    analysis={state.analysis}
                    isLoading={state.busyAction === 'analyzing'}
                    onCopy$={handleCopy}
                  />
                  <BenchmarkPanel
                    t={t}
                    baseline={state.analysis?.baseline ?? null}
                    benchmark={state.benchmark}
                    isLoading={state.busyAction === 'benchmarking'}
                  />
                </>
              )}
            </div>
          </div>
        </main>
      </div>

      <Snackbar
        t={t}
        notice={state.notice}
        onDismiss$={$(() => {
          state.notice = null;
        })}
      />

      <ThemeDialog
        t={t}
        open={state.themeStudioOpen}
        config={state.m3Theme}
        onUpdateConfig$={handleUpdateM3Theme}
        onReset$={handleResetM3Theme}
        onClose$={$(() => {
          state.themeStudioOpen = false;
        })}
      />

      <ReportModal
        t={t}
        report={state.reportModal}
        notice={state.modalNotice}
        onCopy$={$((text: string) => handleCopy(text, 'modal'))}
        onDismissNotice$={$(() => {
          state.modalNotice = null;
        })}
        onClose$={$(() => {
          state.reportModal = null;
          state.modalNotice = null;
        })}
      />
    </div>
  );
});
