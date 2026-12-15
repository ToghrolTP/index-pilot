import { $, component$, useStore, useVisibleTask$ } from '@builder.io/qwik';
import { AnalysisPanel } from './components/AnalysisPanel';
import { BenchmarkPanel } from './components/BenchmarkPanel';
import { ReportModal } from './components/ReportModal';
import { Sidebar } from './components/Sidebar';
import { SqlEditor } from './components/SqlEditor';
import { TopBar } from './components/TopBar';
import { createApiClient } from './lib/api';
import { MESSAGES, dirForLang, formatApiError } from './lib/i18n';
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
  const state = useStore<AppState>({
    lang: 'fa',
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

  useVisibleTask$(async () => {
    try {
      const saved = window.localStorage.getItem(LANG_STORAGE_KEY);
      if (saved === 'en' || saved === 'fa') {
        state.lang = saved;
      }
    } catch {
      // Ignore storage failures in restricted browser contexts.
    }
    applyDocumentLang(state.lang);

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

  const handleToggleLang = $((nextLang: Lang) => {
    state.lang = nextLang;
    applyDocumentLang(nextLang);
    try {
      window.localStorage.setItem(LANG_STORAGE_KEY, nextLang);
    } catch {
      // Ignore storage errors.
    }
  });

  const handleSelectPreset = $((presetId: string) => {
    if (state.busyAction !== 'idle') {
      return;
    }
    const found = state.presets.find((p) => p.id === presetId);
    if (!found) {
      return;
    }
    state.selectedPresetId = found.id;
    state.sql = found.sql;
    state.analysis = null;
    state.benchmark = null;
    state.notice = null;
  });

  const handleAnalyze = $(async () => {
    if (state.busyAction !== 'idle' || state.sql.trim().length === 0) {
      return;
    }
    state.busyAction = 'analyzing';
    state.notice = null;
    state.analysis = null;
    state.benchmark = null;
    try {
      state.analysis = await api.analyze({ sql: state.sql, lang: state.lang });
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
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
      await refreshHealthAndSchema();
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
    } finally {
      state.busyAction = 'idle';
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
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
    } finally {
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
    } catch (err) {
      state.notice = {
        tone: 'danger',
        message: formatApiError(state.lang, err),
      };
    } finally {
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
  const optimizerIndexCount = (state.schema?.tables ?? []).reduce(
    (sum, tbl) => sum + tbl.indexes.filter((idx) => idx.is_optimizer_managed).length,
    0,
  );
  const canBenchmark = Boolean(
    state.analysis && state.analysis.recommendation.suggested_indexes.length > 0,
  );

  return (
    <div>
      <TopBar
        lang={state.lang}
        t={t}
        health={state.health}
        optimizerIndexCount={optimizerIndexCount}
        busyAction={state.busyAction}
        onToggleLang$={handleToggleLang}
        onRefreshHealth$={handleManualRefresh}
        onSeed$={handleSeed}
        onRollback$={handleRollback}
      />

      <main class="g-workbench">
        <Sidebar
          t={t}
          presets={state.presets}
          selectedPresetId={state.selectedPresetId}
          schema={state.schema}
          isBusy={state.busyAction !== 'idle'}
          onSelectPreset$={handleSelectPreset}
        />

        <div class="g-main">
          <SqlEditor
            t={t}
            sql={state.sql}
            busyAction={state.busyAction}
            hasAnalysis={state.analysis !== null}
            canBenchmark={canBenchmark}
            onSqlChange$={$((nextSql: string) => {
              state.sql = nextSql;
            })}
            onAnalyze$={handleAnalyze}
            onBenchmark$={handleBenchmark}
            onExport$={handleExportReport}
          />

          {state.notice && (
            <div class={`g-alert g-alert-${state.notice.tone}`} role="status">
              <span>{state.notice.message}</span>
              <button
                type="button"
                class="g-btn g-btn-m g-btn-outlined"
                onClick$={() => {
                  state.notice = null;
                }}
              >
                {t.dismissNotice}
              </button>
            </div>
          )}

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
