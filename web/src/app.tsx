import { $, component$, useStore, useVisibleTask$ } from '@builder.io/qwik';
import { AnalysisPanel } from './components/AnalysisPanel';
import { BenchmarkPanel } from './components/BenchmarkPanel';
import { ReportModal } from './components/ReportModal';
import { Sidebar } from './components/Sidebar';
import { SqlEditor } from './components/SqlEditor';
import { TopBar, type ThemeChoice } from './components/TopBar';
import { createApiClient } from './lib/api';
import { MESSAGES, dirForLang, formatApiNotice } from './lib/i18n';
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

type BusyAction = 'idle' | 'analyzing' | 'benchmarking' | 'rolling_back' | 'seeding' | 'exporting';

interface AppState {
  lang: Lang;
  theme: ThemeChoice;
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

const LANG_KEY = 'index-pilot-lang';
const THEME_KEY = 'index-pilot-theme';
const api = createApiClient();

function setDocumentLang(lang: Lang): void {
  document.documentElement.lang = lang;
  document.documentElement.dir = dirForLang(lang);
}

function parseTheme(raw: string | null): ThemeChoice {
  return raw === 'ring-light' || raw === 'ring-dark' || raw === 'gruvbox' ? raw : 'gruvbox';
}

function applyTheme(theme: ThemeChoice): void {
  document.documentElement.dataset.theme = theme === 'gruvbox' ? 'gruvbox' : 'ring';
  const scheme = theme === 'ring-light' ? 'light' : 'dark';
  document.querySelector('meta[name="color-scheme"]')?.setAttribute('content', scheme);
}

export const App = component$(() => {
  const state = useStore<AppState>({
    lang: 'fa',
    theme: 'gruvbox',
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
      const savedLang = localStorage.getItem(LANG_KEY);
      if (savedLang === 'en' || savedLang === 'fa') state.lang = savedLang;
      state.theme = parseTheme(localStorage.getItem(THEME_KEY));
    } catch {
      // Ignore storage access errors.
    }
    setDocumentLang(state.lang);
    applyTheme(state.theme);

    const onStorage = (ev: StorageEvent) => {
      if (ev.key === THEME_KEY) {
        state.theme = parseTheme(ev.newValue);
        applyTheme(state.theme);
      }
    };
    window.addEventListener('storage', onStorage);
    cleanup(() => window.removeEventListener('storage', onStorage));

    const [healthRes, presetsRes, schemaRes] = await Promise.allSettled([
      api.getHealth(),
      api.getPresets(),
      api.getSchema(),
    ]);

    if (healthRes.status === 'fulfilled') {
      state.health = healthRes.value;
    } else {
      state.notice = formatApiNotice(state.lang, healthRes.reason);
    }
    if (presetsRes.status === 'fulfilled') {
      state.presets = presetsRes.value;
      if (presetsRes.value.length > 0 && !state.sql.trim()) {
        state.selectedPresetId = presetsRes.value[0].id;
        state.sql = presetsRes.value[0].sql;
      }
    }
    if (schemaRes.status === 'fulfilled') {
      state.schema = schemaRes.value;
    }
  });

  const refreshStatus = $(async (showErrors = false) => {
    if (showErrors) state.notice = null;
    try {
      const health = await api.getHealth();
      state.health = health;
      state.schema = health.db_connected ? await api.getSchema() : null;
    } catch (err) {
      state.health = null;
      state.schema = null;
      if (showErrors) {
        state.notice = formatApiNotice(state.lang, err);
      }
    }
  });

  const handleSelectTheme = $((nextTheme: ThemeChoice) => {
    state.theme = nextTheme;
    applyTheme(nextTheme);
    try {
      localStorage.setItem(THEME_KEY, nextTheme);
    } catch {
      // Ignore storage errors.
    }
  });

  const handleToggleLang = $((nextLang: Lang) => {
    state.lang = nextLang;
    setDocumentLang(nextLang);
    try {
      localStorage.setItem(LANG_KEY, nextLang);
    } catch {
      // Ignore storage errors.
    }
  });

  const handleSelectPreset = $((presetId: string) => {
    if (state.busyAction !== 'idle') return;
    const found = state.presets.find((p) => p.id === presetId);
    if (!found) return;
    state.selectedPresetId = found.id;
    state.sql = found.sql;
    state.analysis = null;
    state.benchmark = null;
    state.notice = null;
  });

  const handleAnalyze = $(async () => {
    if (state.busyAction !== 'idle' || !state.sql.trim()) return;
    state.busyAction = 'analyzing';
    state.notice = null;
    state.analysis = null;
    state.benchmark = null;
    try {
      state.analysis = await api.analyze({ sql: state.sql, lang: state.lang });
    } catch (err) {
      state.notice = formatApiNotice(state.lang, err);
    } finally {
      state.busyAction = 'idle';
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
      state.benchmark = await api.benchmark({
        sql: state.analysis.query,
        indexes: state.analysis.recommendation.suggested_indexes,
        optimized_query: state.analysis.recommendation.optimized_query,
      });
      await refreshStatus(false);
    } catch (err) {
      state.notice = formatApiNotice(state.lang, err);
    } finally {
      state.busyAction = 'idle';
    }
  });

  const handleRollback = $(async () => {
    if (state.busyAction !== 'idle') return;
    state.busyAction = 'rolling_back';
    state.notice = null;
    try {
      const res = await api.rollback();
      await refreshStatus(false);
      const t = MESSAGES[state.lang];
      state.notice = {
        tone: res.dropped_indexes.length > 0 ? 'positive' : 'info',
        message:
          res.dropped_indexes.length > 0
            ? `${t.rollbackSuccessPrefix}: ${res.dropped_indexes.join(', ')}`
            : t.rollbackSuccessEmpty,
      };
    } catch (err) {
      state.notice = formatApiNotice(state.lang, err);
    } finally {
      state.busyAction = 'idle';
    }
  });

  const handleSeed = $(async () => {
    if (state.busyAction !== 'idle') return;
    state.busyAction = 'seeding';
    state.notice = null;
    try {
      const stats = await api.seed();
      await refreshStatus(false);
      const t = MESSAGES[state.lang];
      state.notice = {
        tone: 'positive',
        message: `${t.seedSuccessPrefix} (${stats.total_rows.toLocaleString()} ${t.rowsUnit}, ${stats.elapsed_ms} ms).`,
      };
    } catch (err) {
      state.notice = formatApiNotice(state.lang, err);
    } finally {
      state.busyAction = 'idle';
    }
  });

  const handleExportReport = $(async () => {
    if (state.busyAction !== 'idle' || !state.analysis) return;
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
      state.notice = formatApiNotice(state.lang, err);
    } finally {
      state.busyAction = 'idle';
    }
  });

  const handleCopy = $(async (text: string, target: 'main' | 'modal' = 'main') => {
    const t = MESSAGES[state.lang];
    let msg: NoticeState;
    try {
      await navigator.clipboard.writeText(text);
      msg = { tone: 'positive', message: t.copiedNotice };
    } catch {
      msg = { tone: 'danger', message: `${t.errorPrefix}: ${t.clipboardUnavailable}` };
    }
    if (target === 'modal') {
      state.modalNotice = msg;
    } else {
      state.notice = msg;
    }
  });

  const t = MESSAGES[state.lang];
  const optimizerIndexCount = (state.schema?.tables ?? []).reduce(
    (sum, tbl) => sum + tbl.indexes.filter((idx) => idx.is_optimizer_managed).length,
    0,
  );
  const canBenchmark = Boolean(state.analysis?.recommendation.suggested_indexes.length);

  return (
    <div class="app-shell">
      <TopBar
        lang={state.lang}
        t={t}
        health={state.health}
        optimizerIndexCount={optimizerIndexCount}
        busyAction={state.busyAction}
        theme={state.theme}
        onToggleLang$={handleToggleLang}
        onSelectTheme$={handleSelectTheme}
        onRefreshHealth$={$(() => refreshStatus(true))}
        onSeed$={handleSeed}
        onRollback$={handleRollback}
      />

      <main class="app-layout">
        <Sidebar
          t={t}
          activeTab={state.sidebarTab}
          presets={state.presets}
          selectedPresetId={state.selectedPresetId}
          schema={state.schema}
          isBusy={state.busyAction !== 'idle'}
          onTabChange$={$((next) => {
            state.sidebarTab = next;
          })}
          onSelectPreset$={handleSelectPreset}
        />

        <div class="app-main">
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

          {state.notice && (
            <div
              class={`ring-banner ${
                state.notice.tone === 'danger'
                  ? 'is-error'
                  : state.notice.tone === 'positive'
                    ? 'is-success'
                    : 'is-info'
              }`}
              role={state.notice.tone === 'danger' ? 'alert' : 'status'}
            >
              <span>
                {state.notice.message}
                {state.notice.detail && (
                  <>
                    {' '}
                    <span class="ring-ltr">({state.notice.detail})</span>
                  </>
                )}
              </span>
              <button
                type="button"
                class="ring-btn ring-btn-s"
                onClick$={() => {
                  state.notice = null;
                }}
              >
                {t.dismissNotice}
              </button>
            </div>
          )}

          {state.benchmark ? (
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
      </main>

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
