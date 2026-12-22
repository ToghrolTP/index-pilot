export type Lang = 'en' | 'fa';
export type LlmProviderMode = 'auto' | 'ollama' | 'openai';

export interface HealthResponse {
  status: string;
  db_connected: boolean;
  db_detail: string;
  llm_provider: LlmProviderMode;
  llm_status: string;
}

export interface PresetQuery {
  id: string;
  title: string;
  description: string;
  sql: string;
}

export interface PresetsResponse {
  presets: PresetQuery[];
}

export interface ColumnInfo {
  name: string;
  data_type: string;
  is_nullable: boolean;
  is_primary_key: boolean;
}

export interface IndexInfo {
  table_name: string;
  index_name: string;
  definition: string;
  is_optimizer_managed: boolean;
}

export interface TableSchema {
  name: string;
  estimated_rows: number;
  columns: ColumnInfo[];
  indexes: IndexInfo[];
}

export interface SchemaContext {
  tables: TableSchema[];
}

export interface PlanMetrics {
  execution_time_ms: number;
  planning_time_ms: number;
  total_cost: number;
  startup_cost: number;
  actual_rows: number;
  shared_hit_blocks: number;
  shared_read_blocks: number;
  scan_types: string[];
  raw_plan: unknown;
}

export interface SuggestedIndex {
  name: string;
  table: string;
  ddl: string;
  rationale: string;
}

export interface AiRecommendation {
  lang: Lang;
  provider_used: string;
  bottleneck_summary: string;
  suggested_indexes: SuggestedIndex[];
  optimized_query: string | null;
}

export interface AnalysisResult {
  query: string;
  baseline: PlanMetrics;
  recommendation: AiRecommendation;
}

export interface SpeedupSummary {
  execution_time_speedup: number;
  execution_time_reduction_pct: number;
  cost_reduction_pct: number;
  shared_read_reduction_pct: number;
}

export interface BenchmarkReport {
  query: string;
  applied_indexes: SuggestedIndex[];
  before: PlanMetrics;
  after: PlanMetrics;
  speedup: SpeedupSummary;
  optimized_query: string | null;
  after_optimized: PlanMetrics | null;
  optimized_speedup: SpeedupSummary | null;
}

export interface SeedStats {
  customers: number;
  products: number;
  orders: number;
  order_items: number;
  total_rows: number;
  elapsed_ms: number;
}

export interface AnalyzeRequest {
  sql: string;
  lang?: Lang;
}

export interface BenchmarkRequest {
  sql: string;
  indexes: SuggestedIndex[];
  optimized_query?: string | null;
}

export interface RollbackResponse {
  dropped_indexes: string[];
}

export interface ReportRequest {
  analysis: AnalysisResult;
  benchmark?: BenchmarkReport | null;
  lang: Lang;
}

export interface ReportResponse {
  filename: string;
  markdown: string;
}

export interface ErrorDetail {
  code: string;
  message: string;
}

export interface ErrorEnvelope {
  error: ErrorDetail;
}

export interface NoticeState {
  tone: 'positive' | 'danger' | 'info';
  message: string;
  detail?: string;
}
