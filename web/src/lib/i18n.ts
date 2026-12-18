import { ApiRequestError } from './api';
import type { Lang } from './types';

export const BACKEND_ERROR_CODES = [
  'unsafe_query',
  'invalid_index_ddl',
  'sql_error',
  'database_unavailable',
  'database_error',
  'llm_unavailable',
  'llm_parse_error',
  'operation_in_progress',
  'invalid_json',
  'payload_too_large',
  'unsupported_media_type',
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
  presetsTab: string;
  schemaTab: string;
  toggleThemeToLight: string;
  toggleThemeToDark: string;
  presetsHeading: string;
  presetsEmpty: string;
  schemaHeading: string;
  schemaEmpty: string;
  columnsLabel: string;
  indexesLabel: string;
  primaryKeyBadge: string;
  optimizerIndexBadge: string;
  sqlEditorHeading: string;
  sqlReadOnlyBadge: string;
  linesUnit: string;
  charsUnit: string;
  copySqlBtn: string;
  copiedShort: string;
  shortcutAnalyze: string;
  analyzeBtn: string;
  analyzingBtn: string;
  benchmarkBtn: string;
  benchmarkingBtn: string;
  exportBtn: string;
  exportingBtn: string;
  dismissNotice: string;
  emptyBenchTitle: string;
  emptyBenchBody: string;
  tablesUnit: string;
  readyDatasetSummary: string;
  emptyDatasetPrompt: string;
  stepAnalyze: string;
  stepBenchmark: string;
  stepExport: string;
  analysisHeading: string;
  analysisEmpty: string;
  analysisLangMismatchHint: string;
  providerBadge: string;
  bottleneckHeading: string;
  suggestedIndexesHeading: string;
  noIndexesSuggested: string;
  rewrittenQueryHeading: string;
  copyBtn: string;
  copiedNotice: string;
  benchmarkHeading: string;
  baselineHeading: string;
  benchmarkEmpty: string;
  tableCaption: string;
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
  clipboardUnavailable: string;
  errorPrefix: string;
  noDataPlaceholder: string;
  navWorkbench: string;
  navPresets: string;
  navSchema: string;
  navAriaLabel: string;
  themeStudioBtn: string;
  themeStudioTitle: string;
  themeStudioSubtitle: string;
  themeSeedLabel: string;
  themeCustomColorLabel: string;
  themeModeLabel: string;
  themeModeSystem: string;
  themeModeLight: string;
  themeModeDark: string;
  themeVariantLabel: string;
  themeVariantTonalSpot: string;
  themeVariantExpressive: string;
  themeVariantVibrant: string;
  themeVariantFidelity: string;
  themeVariantNeutral: string;
  themeVariantMonochrome: string;
  themeContrastLabel: string;
  themeContrastStandard: string;
  themeContrastMedium: string;
  themeContrastHigh: string;
  themePreviewLabel: string;
  themeResetBtn: string;
  themeRolePrimary: string;
  themeRoleSecondary: string;
  themeRoleTertiary: string;
  themeRoleSurface: string;
  themeRoleSuccess: string;
  themeRoleError: string;
  seedCobalt: string;
  seedIndigo: string;
  seedTeal: string;
  seedEmerald: string;
  seedTerracotta: string;
  seedOchre: string;
}

export const MESSAGES: Record<Lang, UiMessages> = {
  fa: {
    appTitle: 'Index Pilot',
    appSubtitle: 'بهینه‌ساز هوشمند کوئری و ایندکس PostgreSQL',
    dbLabel: 'PostgreSQL',
    dbConnected: 'متصل',
    dbDisconnected: 'قطع',
    dbRefreshHint: 'بروزرسانی وضعیت اتصال و ساختار جداول',
    llmLabel: 'LLM',
    seedDb: 'داده نمونه',
    seedingDb: 'در حال بارگذاری...',
    rollback: 'حذف ایندکس‌ها',
    rollingBack: 'در حال حذف...',
    presetsTab: 'کوئری‌های نمونه',
    schemaTab: 'جداول و اسکیما',
    toggleThemeToLight: 'تغییر به تم روشن',
    toggleThemeToDark: 'تغییر به تم تیره',
    presetsHeading: 'کوئری‌های نمونه (کند)',
    presetsEmpty: 'هنوز کوئری نمونه‌ای دریافت نشده است.',
    schemaHeading: 'ساختار جداول (Schema)',
    schemaEmpty: 'جدولی در اسکیمای public نیست. «داده نمونه» را اجرا کنید.',
    columnsLabel: 'ستون‌ها',
    indexesLabel: 'ایندکس‌ها',
    primaryKeyBadge: 'PK',
    optimizerIndexBadge: 'بهینه‌ساز',
    sqlEditorHeading: 'ویرایشگر کوئری SQL',
    sqlReadOnlyBadge: 'فقط SELECT',
    linesUnit: 'خط',
    charsUnit: 'کاراکتر',
    copySqlBtn: 'کپی SQL',
    copiedShort: 'کپی شد',
    shortcutAnalyze: 'Ctrl+Enter',
    analyzeBtn: 'تحلیل کوئری',
    analyzingBtn: 'در حال تحلیل...',
    benchmarkBtn: 'اعمال و بنچمارک',
    benchmarkingBtn: 'در حال بنچمارک...',
    exportBtn: 'گزارش Markdown',
    exportingBtn: 'در حال تولید گزارش...',
    dismissNotice: 'بستن',
    emptyBenchTitle: 'آماده اجرای EXPLAIN ANALYZE',
    emptyBenchBody:
      'یک کوئری نمونه انتخاب کنید یا کوئری SELECT خود را ویرایش کرده و «تحلیل کوئری» را بزنید.',
    tablesUnit: 'جدول',
    readyDatasetSummary: 'پایگاه‌داده آماده بنچمارک',
    emptyDatasetPrompt: 'هنوز جدولی در اسکیمای public ایجاد نشده است.',
    stepAnalyze: 'تحلیل EXPLAIN و پیشنهاد ایندکس',
    stepBenchmark: 'اعمال idx_opt_* و بنچمارک',
    stepExport: 'خروجی گزارش Markdown',
    analysisHeading: 'تحلیل هوش مصنوعی و ایندکس‌های پیشنهادی',
    analysisEmpty: 'یک کوئری SELECT وارد کرده و «تحلیل کوئری» را بزنید.',
    analysisLangMismatchHint:
      'تحلیل فعلی به انگلیسی تولید شده است؛ برای دریافت خلاصه فارسی دوباره «تحلیل کوئری» را بزنید.',
    providerBadge: 'سرویس هوش مصنوعی',
    bottleneckHeading: 'خلاصه گلوگاه اجرایی',
    suggestedIndexesHeading: 'ایندکس‌های پیشنهادی',
    noIndexesSuggested: 'ایندکس جدیدی پیشنهاد نشده است.',
    rewrittenQueryHeading: 'کوئری بازنویسی‌شده پیشنهادی',
    copyBtn: 'کپی',
    copiedNotice: 'متن در کلیپ‌بورد کپی شد.',
    benchmarkHeading: 'مقایسه عملکرد قبل و بعد از ایندکس',
    baselineHeading: 'شاخص‌های اجرای پایه (قبل از ایندکس)',
    benchmarkEmpty:
      'پس از تحلیل، «اعمال و بنچمارک» را برای اندازه‌گیری سرعت قبل و بعد اجرا کنید.',
    tableCaption: 'جدول مقایسه شاخص‌های اجرای PostgreSQL قبل و بعد از ایندکس‌گذاری',
    speedupKpi: 'افزایش سرعت اجرا',
    latencyReductionKpi: 'کاهش زمان اجرا',
    costReductionKpi: 'کاهش هزینه پلن',
    readReductionKpi: 'کاهش خواندن دیسک',
    metricCol: 'شاخص',
    beforeCol: 'قبل',
    afterIndexesCol: 'بعد (ایندکس‌ها)',
    afterOptimizedCol: 'بعد (بازنویسی کوئری)',
    execTimeLabel: 'زمان اجرا (ms)',
    planningTimeLabel: 'زمان برنامه‌ریزی (ms)',
    totalCostLabel: 'هزینه کل',
    sharedHitLabel: 'بلاک‌های کش (Hit)',
    sharedReadLabel: 'بلاک‌های خوانده‌شده (Read)',
    actualRowsLabel: 'تعداد سطرهای واقعی',
    scanTypesLabel: 'نوع اسکن‌ها',
    barsExecTitle: 'مقایسه زمان اجرا (کمتر بهتر است)',
    barsCostTitle: 'مقایسه هزینه تخمینی پلن (کمتر بهتر است)',
    rawExplainSummary: 'مشاهده خروجی خام EXPLAIN (FORMAT JSON)',
    reportModalTitle: 'پیش‌نمایش گزارش Markdown',
    downloadMd: 'دانلود فایل .md',
    closeBtn: 'بستن',
    seedSuccessPrefix: 'داده نمونه تجارت الکترونیک بارگذاری شد',
    rowsUnit: 'ردیف',
    rollbackSuccessEmpty: 'ایندکس idx_opt_* فعالی برای حذف یافت نشد.',
    rollbackSuccessPrefix: 'ایندکس‌های حذف‌شده',
    clipboardUnavailable: 'دسترسی به کلیپ‌بورد در دسترس نیست.',
    errorPrefix: 'خطا',
    noDataPlaceholder: '--',
    navWorkbench: 'میز کار',
    navPresets: 'نمونه‌ها',
    navSchema: 'اسکیما',
    navAriaLabel: 'ناوبری اصلی',
    themeStudioBtn: 'استودیوی رنگ Material 3',
    themeStudioTitle: 'استودیوی رنگ پویا (Material 3)',
    themeStudioSubtitle: 'محاسبه زنده ۴۹ نقش رنگی در فضای HCT با پشتیبانی کنتراست',
    themeSeedLabel: 'رنگ پایه (Seed Color)',
    themeCustomColorLabel: 'انتخاب رنگ دلخواه',
    themeModeLabel: 'حالت روشنایی',
    themeModeSystem: 'سیستم',
    themeModeLight: 'روشن',
    themeModeDark: 'تیره',
    themeVariantLabel: 'الگوریتم پالت پویا',
    themeVariantTonalSpot: 'Tonal Spot',
    themeVariantExpressive: 'Expressive',
    themeVariantVibrant: 'Vibrant',
    themeVariantFidelity: 'Fidelity',
    themeVariantNeutral: 'Neutral',
    themeVariantMonochrome: 'Monochrome',
    themeContrastLabel: 'سطح کنتراست دسترس‌پذیری',
    themeContrastStandard: 'استاندارد (AA)',
    themeContrastMedium: 'متوسط',
    themeContrastHigh: 'بالا (AAA)',
    themePreviewLabel: 'پیش‌نمایش نقش‌های رنگی فعال',
    themeResetBtn: 'بازنشانی پیش‌فرض',
    themeRolePrimary: 'Primary',
    themeRoleSecondary: 'Secondary',
    themeRoleTertiary: 'Tertiary',
    themeRoleSurface: 'Surface',
    themeRoleSuccess: 'Harmonized',
    themeRoleError: 'Error',
    seedCobalt: 'کبالت',
    seedIndigo: 'نیلی',
    seedTeal: 'سبزآبی',
    seedEmerald: 'زمردی',
    seedTerracotta: 'سفالی',
    seedOchre: 'کهربایی',
  },
  en: {
    appTitle: 'Index Pilot',
    appSubtitle: 'AI PostgreSQL Query Optimizer & Index Advisor',
    dbLabel: 'PostgreSQL',
    dbConnected: 'Connected',
    dbDisconnected: 'Disconnected',
    dbRefreshHint: 'Refresh database health and schema',
    llmLabel: 'LLM',
    seedDb: 'Seed DB',
    seedingDb: 'Seeding...',
    rollback: 'Rollback',
    rollingBack: 'Rolling back...',
    presetsTab: 'Presets',
    schemaTab: 'Schema',
    toggleThemeToLight: 'Switch to light theme',
    toggleThemeToDark: 'Switch to dark theme',
    presetsHeading: 'Slow Preset Queries',
    presetsEmpty: 'No preset queries loaded.',
    schemaHeading: 'Schema Explorer',
    schemaEmpty: 'No tables found in public schema. Click "Seed DB" to populate sample data.',
    columnsLabel: 'Columns',
    indexesLabel: 'Indexes',
    primaryKeyBadge: 'PK',
    optimizerIndexBadge: 'Optimizer',
    sqlEditorHeading: 'SQL Query Editor',
    sqlReadOnlyBadge: 'Read-only SELECT',
    linesUnit: 'lines',
    charsUnit: 'chars',
    copySqlBtn: 'Copy SQL',
    copiedShort: 'Copied',
    shortcutAnalyze: 'Ctrl+Enter',
    analyzeBtn: 'Analyze Query',
    analyzingBtn: 'Analyzing...',
    benchmarkBtn: 'Apply & Benchmark',
    benchmarkingBtn: 'Benchmarking...',
    exportBtn: 'Export Markdown',
    exportingBtn: 'Generating Report...',
    dismissNotice: 'Dismiss',
    emptyBenchTitle: 'Ready for EXPLAIN ANALYZE',
    emptyBenchBody:
      'Pick a slow preset from the supporting pane or edit the SELECT query above, then run Analyze Query.',
    tablesUnit: 'tables',
    readyDatasetSummary: 'Dataset ready',
    emptyDatasetPrompt: 'No tables found in public schema yet.',
    stepAnalyze: 'EXPLAIN & AI Index Advice',
    stepBenchmark: 'Apply idx_opt_* & Benchmark',
    stepExport: 'Export Markdown Report',
    analysisHeading: 'AI Diagnosis & Index Suggestions',
    analysisEmpty: 'Select a preset or write a SELECT query, then click Analyze Query.',
    analysisLangMismatchHint:
      'Current analysis was generated in Persian; run Analyze Query again for English AI prose.',
    providerBadge: 'AI Provider',
    bottleneckHeading: 'Bottleneck Summary',
    suggestedIndexesHeading: 'Suggested Indexes',
    noIndexesSuggested: 'No new indexes suggested.',
    rewrittenQueryHeading: 'Suggested Query Rewrite',
    copyBtn: 'Copy',
    copiedNotice: 'Copied to clipboard.',
    benchmarkHeading: 'Before vs. After Benchmark',
    baselineHeading: 'Baseline Execution Metrics',
    benchmarkEmpty:
      'Run Apply & Benchmark after analyzing to measure Before vs. After speedup.',
    tableCaption: 'PostgreSQL execution metrics comparison before and after index optimization',
    speedupKpi: 'Execution Speedup',
    latencyReductionKpi: 'Execution Time Drop',
    costReductionKpi: 'Planner Cost Drop',
    readReductionKpi: 'Disk Read Reduction',
    metricCol: 'Metric',
    beforeCol: 'Before',
    afterIndexesCol: 'After (Indexes)',
    afterOptimizedCol: 'After (Rewritten SQL)',
    execTimeLabel: 'Execution Time (ms)',
    planningTimeLabel: 'Planning Time (ms)',
    totalCostLabel: 'Total Cost',
    sharedHitLabel: 'Shared Hit Blocks',
    sharedReadLabel: 'Shared Read Blocks',
    actualRowsLabel: 'Actual Rows',
    scanTypesLabel: 'Scan Types',
    barsExecTitle: 'Execution Time Comparison (lower is better)',
    barsCostTitle: 'Planner Cost Comparison (lower is better)',
    rawExplainSummary: 'Inspect Raw EXPLAIN (FORMAT JSON)',
    reportModalTitle: 'Markdown Report Preview',
    downloadMd: 'Download .md',
    closeBtn: 'Close',
    seedSuccessPrefix: 'Sample e-commerce dataset seeded',
    rowsUnit: 'rows',
    rollbackSuccessEmpty: 'No active idx_opt_* indexes found to drop.',
    rollbackSuccessPrefix: 'Dropped optimizer indexes',
    clipboardUnavailable: 'Clipboard API unavailable',
    errorPrefix: 'Error',
    noDataPlaceholder: '--',
    navWorkbench: 'Workbench',
    navPresets: 'Presets',
    navSchema: 'Schema',
    navAriaLabel: 'Primary navigation',
    themeStudioBtn: 'Material 3 Theme Studio',
    themeStudioTitle: 'Material 3 Dynamic Color Studio',
    themeStudioSubtitle: 'Live HCT algorithmic generation of 49 M3 roles & contrast levels',
    themeSeedLabel: 'Seed Color (HCT Source)',
    themeCustomColorLabel: 'Custom Hex Color',
    themeModeLabel: 'Color Polarity',
    themeModeSystem: 'System',
    themeModeLight: 'Light',
    themeModeDark: 'Dark',
    themeVariantLabel: 'Dynamic Scheme Variant',
    themeVariantTonalSpot: 'Tonal Spot',
    themeVariantExpressive: 'Expressive',
    themeVariantVibrant: 'Vibrant',
    themeVariantFidelity: 'Fidelity',
    themeVariantNeutral: 'Neutral',
    themeVariantMonochrome: 'Monochrome',
    themeContrastLabel: 'Accessibility Contrast',
    themeContrastStandard: 'Standard (AA)',
    themeContrastMedium: 'Medium',
    themeContrastHigh: 'High (AAA)',
    themePreviewLabel: 'Active Tonal Roles Preview',
    themeResetBtn: 'Reset Defaults',
    themeRolePrimary: 'Primary',
    themeRoleSecondary: 'Secondary',
    themeRoleTertiary: 'Tertiary',
    themeRoleSurface: 'Surface',
    themeRoleSuccess: 'Harmonized',
    themeRoleError: 'Error',
    seedCobalt: 'Cobalt',
    seedIndigo: 'Indigo',
    seedTeal: 'Teal',
    seedEmerald: 'Emerald',
    seedTerracotta: 'Terracotta',
    seedOchre: 'Ochre',
  },
};

export function dirForLang(lang: Lang): 'rtl' | 'ltr' {
  return lang === 'fa' ? 'rtl' : 'ltr';
}

export function formatApiError(lang: Lang, err: unknown): string {
  if (!(err instanceof ApiRequestError)) {
    const raw = err instanceof Error ? err.message : String(err);
    return lang === 'fa' ? `خطای غیرمنتظره: ${raw}` : `Unexpected error: ${raw}`;
  }

  if (lang === 'fa') {
    switch (err.code) {
      case 'unsafe_query':
        return `کوئری ناامن یا غیر-SELECT مسدود شد: ${err.message}`;
      case 'invalid_index_ddl':
        return `دستور ساخت ایندکس (DDL) معتبر نیست: ${err.message}`;
      case 'sql_error':
        return `خطای SQL در PostgreSQL: ${err.message}`;
      case 'database_unavailable':
        return 'PostgreSQL در دسترس نیست. لطفاً اتصال پایگاه‌داده را بررسی کنید.';
      case 'database_error':
        return `عملیات پایگاه‌داده با خطا مواجه شد: ${err.message}`;
      case 'llm_unavailable':
        return `سرویس هوش مصنوعی در دسترس نیست (Ollama / Cloud): ${err.message}`;
      case 'llm_parse_error':
        return `پاسخ مدل هوش مصنوعی قالب JSON معتبر نداشت: ${err.message}`;
      case 'operation_in_progress':
        return 'عملیات تغییر پایگاه‌داده دیگری هم‌اکنون در حال اجراست. لحظه‌ای صبر کنید.';
      case 'invalid_json':
        return `ساختار درخواست JSON معتبر نیست: ${err.message}`;
      case 'payload_too_large':
        return 'حجم درخواست بیش از حد مجاز (۲ مگابایت) است.';
      case 'unsupported_media_type':
        return 'نوع محتوای درخواست باید application/json باشد.';
      case 'internal_error':
        return `خطای داخلی سرور: ${err.message}`;
      case 'network_error':
        return `برقراری ارتباط با سرور API ناممکن بود (${err.message}).`;
      case 'http_error':
        return `پاسخ نامعتبر از سرور (${err.status}): ${err.message}`;
      default:
        return `خطای ${err.code}: ${err.message}`;
    }
  }

  switch (err.code) {
    case 'unsafe_query':
      return `Unsafe or non-SELECT query rejected: ${err.message}`;
    case 'invalid_index_ddl':
      return `Invalid optimizer index DDL: ${err.message}`;
    case 'sql_error':
      return `PostgreSQL SQL error: ${err.message}`;
    case 'database_unavailable':
      return 'PostgreSQL is unreachable. Ensure the database container is running.';
    case 'database_error':
      return `Database operation failed: ${err.message}`;
    case 'llm_unavailable':
      return `AI advisor unavailable: ${err.message}`;
    case 'llm_parse_error':
      return `AI response was not valid structured JSON: ${err.message}`;
    case 'operation_in_progress':
      return 'Another database mutation is currently running. Please wait.';
    case 'invalid_json':
      return `Invalid JSON request body: ${err.message}`;
    case 'payload_too_large':
      return 'Request payload exceeds the 2 MiB API limit.';
    case 'unsupported_media_type':
      return 'Request Content-Type must be application/json.';
    case 'internal_error':
      return `Internal API server error: ${err.message}`;
    case 'network_error':
      return `Unable to reach the Index Pilot API server (${err.message}).`;
    case 'http_error':
      return `Unexpected HTTP ${err.status} response: ${err.message}`;
    default:
      return `${err.code}: ${err.message}`;
  }
}
