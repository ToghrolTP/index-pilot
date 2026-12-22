import { ApiRequestError } from './api';
import type { Lang, NoticeState } from './types';

export const BACKEND_ERROR_CODES = [
  'unsafe_query',
  'invalid_index_ddl',
  'sql_error',
  'database_unavailable',
  'database_error',
  'llm_unavailable',
  'llm_parse_error',
  'operation_in_progress',
  'internal_error',
] as const;

export interface UiMessages {
  appTitle: string;
  appSubtitle: string;
  dbLabel: string;
  dbConnected: string;
  dbDisconnected: string;
  dbRefreshHint: string;
  llmLabel: string;
  seedDb: string;
  seedingDb: string;
  rollback: string;
  rollingBack: string;
  themeGruvbox: string;
  themeRingLight: string;
  themeRingDark: string;
  themeGroupLabel: string;
  presetsTab: string;
  schemaTab: string;
  presetsEmpty: string;
  schemaEmpty: string;
  columnsLabel: string;
  indexesLabel: string;
  primaryKeyBadge: string;
  optimizerIndexBadge: string;
  sqlEditorHeading: string;
  shortcutAnalyze: string;
  linesUnit: string;
  charsUnit: string;
  copyBtn: string;
  copiedShort: string;
  analyzeBtn: string;
  analyzingBtn: string;
  benchmarkBtn: string;
  benchmarkingBtn: string;
  exportBtn: string;
  exportingBtn: string;
  dismissNotice: string;
  analysisHeading: string;
  analysisEmpty: string;
  analysisLangMismatchHint: string;
  bottleneckHeading: string;
  suggestedIndexesHeading: string;
  noIndexesSuggested: string;
  rewrittenQueryHeading: string;
  benchmarkHeading: string;
  baselineHeading: string;
  benchmarkEmpty: string;
  speedupKpi: string;
  latencyReductionKpi: string;
  costReductionKpi: string;
  readReductionKpi: string;
  metricCol: string;
  beforeCol: string;
  afterIndexesCol: string;
  afterOptimizedCol: string;
  execTimeLabel: string;
  planningTimeLabel: string;
  totalCostLabel: string;
  sharedHitLabel: string;
  sharedReadLabel: string;
  actualRowsLabel: string;
  scanTypesLabel: string;
  barsExecTitle: string;
  barsCostTitle: string;
  rawExplainSummary: string;
  reportModalTitle: string;
  downloadMd: string;
  closeBtn: string;
  seedSuccessPrefix: string;
  rowsUnit: string;
  rollbackSuccessEmpty: string;
  rollbackSuccessPrefix: string;
  copiedNotice: string;
  clipboardUnavailable: string;
  errorPrefix: string;
  noData: string;
  errorMessages: Record<string, string>;
}

const FA: UiMessages = {
  appTitle: 'Index Pilot',
  appSubtitle: 'بهینه‌سازی کوئری PostgreSQL با کمک هوش مصنوعی',
  dbLabel: 'PostgreSQL',
  dbConnected: 'متصل',
  dbDisconnected: 'قطع',
  dbRefreshHint: 'برای بررسی مجدد کلیک کنید',
  llmLabel: 'LLM',
  seedDb: 'داده نمونه',
  seedingDb: 'در حال ایجاد...',
  rollback: 'حذف ایندکس‌ها',
  rollingBack: 'در حال حذف...',
  themeGruvbox: 'Gruvbox',
  themeRingLight: 'Ring روشن',
  themeRingDark: 'Ring تیره',
  themeGroupLabel: 'پوسته رنگی',
  presetsTab: 'کوئری‌های آماده',
  schemaTab: 'ساختار جداول',
  presetsEmpty: 'کوئری آماده‌ای دریافت نشد.',
  schemaEmpty: 'جدولی یافت نشد. داده نمونه را بسازید.',
  columnsLabel: 'ستون‌ها',
  indexesLabel: 'ایندکس‌ها',
  primaryKeyBadge: 'PK',
  optimizerIndexBadge: 'بهینه‌ساز',
  sqlEditorHeading: 'ویرایشگر SQL',
  shortcutAnalyze: 'Ctrl+Enter',
  linesUnit: 'خط',
  charsUnit: 'کاراکتر',
  copyBtn: 'کپی',
  copiedShort: 'کپی شد',
  analyzeBtn: 'تحلیل کوئری',
  analyzingBtn: 'در حال تحلیل...',
  benchmarkBtn: 'اعمال و بنچمارک',
  benchmarkingBtn: 'در حال بنچمارک...',
  exportBtn: 'گزارش Markdown',
  exportingBtn: 'در حال تولید...',
  dismissNotice: 'بستن',
  analysisHeading: 'پیشنهاد هوش مصنوعی',
  analysisEmpty: 'یک کوئری انتخاب کنید و روی تحلیل کوئری بزنید.',
  analysisLangMismatchHint: 'تحلیل قبلی به زبان دیگری است. برای زبان فعلی دوباره تحلیل کنید.',
  bottleneckHeading: 'خلاصه گلوگاه',
  suggestedIndexesHeading: 'ایندکس‌های پیشنهادی',
  noIndexesSuggested: 'ایندکس جدیدی پیشنهاد نشده است.',
  rewrittenQueryHeading: 'کوئری بازنویسی‌شده',
  benchmarkHeading: 'مقایسه قبل و بعد',
  baselineHeading: 'شاخص‌های پایه',
  benchmarkEmpty: 'پس از تحلیل، روی اعمال و بنچمارک کلیک کنید.',
  speedupKpi: 'افزایش سرعت',
  latencyReductionKpi: 'کاهش زمان اجرا',
  costReductionKpi: 'کاهش هزینه',
  readReductionKpi: 'کاهش خواندن دیسک',
  metricCol: 'شاخص',
  beforeCol: 'قبل',
  afterIndexesCol: 'بعد (ایندکس)',
  afterOptimizedCol: 'بعد (بازنویسی)',
  execTimeLabel: 'زمان اجرا',
  planningTimeLabel: 'زمان برنامه‌ریزی',
  totalCostLabel: 'هزینه کل',
  sharedHitLabel: 'بلاک کش (Hit)',
  sharedReadLabel: 'بلاک دیسک (Read)',
  actualRowsLabel: 'تعداد سطر واقعی',
  scanTypesLabel: 'نوع اسکن',
  barsExecTitle: 'زمان اجرا',
  barsCostTitle: 'هزینه کل',
  rawExplainSummary: 'مشاهده JSON خام EXPLAIN',
  reportModalTitle: 'پیش‌نمایش گزارش Markdown',
  downloadMd: 'دانلود .md',
  closeBtn: 'بستن',
  seedSuccessPrefix: 'داده نمونه ایجاد شد',
  rowsUnit: 'سطر',
  rollbackSuccessEmpty: 'ایندکس idx_opt_* برای حذف وجود نداشت.',
  rollbackSuccessPrefix: 'ایندکس‌های حذف‌شده',
  copiedNotice: 'در کلیپ‌بورد کپی شد.',
  clipboardUnavailable: 'دسترسی به کلیپ‌بورد امکان‌پذیر نیست.',
  errorPrefix: 'خطا',
  noData: '—',
  errorMessages: {
    unsafe_query: 'فقط کوئری‌های خواندنی SELECT / WITH مجاز هستند.',
    invalid_index_ddl: 'دستور CREATE INDEX نامعتبر است (پیشوند idx_opt_* الزامی است).',
    sql_error: 'خطای SQL در PostgreSQL.',
    database_unavailable: 'اتصال به PostgreSQL برقرار نیست.',
    database_error: 'عملیات پایگاه داده ناموفق بود.',
    llm_unavailable: 'سرویس هوش مصنوعی در دسترس نیست.',
    llm_parse_error: 'پاسخ مدل هوش مصنوعی قابل پردازش نبود.',
    operation_in_progress: 'عملیات دیگری در حال اجرا است.',
    internal_error: 'خطای داخلی سرور.',
    network_error: 'ارتباط با سرور API برقرار نشد.',
    http_error: 'پاسخ نامعتبر از سرور.',
  },
};

const EN: UiMessages = {
  appTitle: 'Index Pilot',
  appSubtitle: 'AI-Assisted PostgreSQL Query Optimizer',
  dbLabel: 'PostgreSQL',
  dbConnected: 'Connected',
  dbDisconnected: 'Disconnected',
  dbRefreshHint: 'Click to refresh status',
  llmLabel: 'LLM',
  seedDb: 'Seed DB',
  seedingDb: 'Seeding...',
  rollback: 'Rollback',
  rollingBack: 'Dropping...',
  themeGruvbox: 'Gruvbox',
  themeRingLight: 'Ring Light',
  themeRingDark: 'Ring Dark',
  themeGroupLabel: 'Color scheme',
  presetsTab: 'Presets',
  schemaTab: 'Schema',
  presetsEmpty: 'No preset queries loaded.',
  schemaEmpty: 'No tables found. Click Seed DB first.',
  columnsLabel: 'Columns',
  indexesLabel: 'Indexes',
  primaryKeyBadge: 'PK',
  optimizerIndexBadge: 'opt',
  sqlEditorHeading: 'SQL Editor',
  shortcutAnalyze: 'Ctrl+Enter',
  linesUnit: 'lines',
  charsUnit: 'chars',
  copyBtn: 'Copy',
  copiedShort: 'Copied',
  analyzeBtn: 'Analyze Query',
  analyzingBtn: 'Analyzing...',
  benchmarkBtn: 'Apply & Benchmark',
  benchmarkingBtn: 'Benchmarking...',
  exportBtn: 'Export Markdown',
  exportingBtn: 'Generating...',
  dismissNotice: 'Dismiss',
  analysisHeading: 'AI Recommendation',
  analysisEmpty: 'Select or enter a query, then click Analyze Query.',
  analysisLangMismatchHint: 'This result is in the other language. Re-run to translate.',
  bottleneckHeading: 'Bottleneck Summary',
  suggestedIndexesHeading: 'Suggested Indexes',
  noIndexesSuggested: 'No new indexes suggested.',
  rewrittenQueryHeading: 'Rewritten Query',
  benchmarkHeading: 'Before vs. After',
  baselineHeading: 'Baseline Metrics',
  benchmarkEmpty: 'Run Analyze, then click Apply & Benchmark.',
  speedupKpi: 'Speedup',
  latencyReductionKpi: 'Execution Time Drop',
  costReductionKpi: 'Cost Reduction',
  readReductionKpi: 'Disk Read Reduction',
  metricCol: 'Metric',
  beforeCol: 'Before',
  afterIndexesCol: 'After (Indexes)',
  afterOptimizedCol: 'After (Rewritten)',
  execTimeLabel: 'Execution Time',
  planningTimeLabel: 'Planning Time',
  totalCostLabel: 'Total Cost',
  sharedHitLabel: 'Shared Hit Blocks',
  sharedReadLabel: 'Shared Read Blocks',
  actualRowsLabel: 'Actual Rows',
  scanTypesLabel: 'Scan Types',
  barsExecTitle: 'Execution Time',
  barsCostTitle: 'Total Cost',
  rawExplainSummary: 'Raw EXPLAIN JSON',
  reportModalTitle: 'Markdown Report Preview',
  downloadMd: 'Download .md',
  closeBtn: 'Close',
  seedSuccessPrefix: 'Sample dataset seeded',
  rowsUnit: 'rows',
  rollbackSuccessEmpty: 'No idx_opt_* indexes found to drop.',
  rollbackSuccessPrefix: 'Dropped indexes',
  copiedNotice: 'Copied to clipboard.',
  clipboardUnavailable: 'Clipboard access unavailable.',
  errorPrefix: 'Error',
  noData: '—',
  errorMessages: {
    unsafe_query: 'Only read-only SELECT / WITH queries are allowed.',
    invalid_index_ddl: 'Invalid CREATE INDEX statement (must use idx_opt_*).',
    sql_error: 'PostgreSQL rejected the SQL query.',
    database_unavailable: 'PostgreSQL is unreachable.',
    database_error: 'Database operation failed.',
    llm_unavailable: 'AI service is unavailable.',
    llm_parse_error: 'Could not parse the AI JSON response.',
    operation_in_progress: 'Another operation is already running.',
    internal_error: 'Internal server error.',
    network_error: 'Could not reach the API server.',
    http_error: 'Unexpected response from the server.',
  },
};

export const MESSAGES: Record<Lang, UiMessages> = { fa: FA, en: EN };

export function dirForLang(lang: Lang): 'rtl' | 'ltr' {
  return lang === 'fa' ? 'rtl' : 'ltr';
}

export function formatApiNotice(lang: Lang, err: unknown): NoticeState {
  const t = MESSAGES[lang];
  if (err instanceof ApiRequestError) {
    const label = t.errorMessages[err.code] ?? t.errorMessages.http_error;
    return err.message
      ? { tone: 'danger', message: label, detail: err.message }
      : { tone: 'danger', message: label };
  }
  const msg = err instanceof Error ? err.message : String(err);
  return { tone: 'danger', message: t.errorPrefix, detail: msg };
}

export function formatApiError(lang: Lang, err: unknown): string {
  const notice = formatApiNotice(lang, err);
  if (!notice.detail) return notice.message;
  return err instanceof ApiRequestError
    ? `${notice.message} (${notice.detail})`
    : `${notice.message}: ${notice.detail}`;
}
