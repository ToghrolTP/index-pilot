import type {
  AnalysisResult,
  AnalyzeRequest,
  BenchmarkReport,
  BenchmarkRequest,
  ErrorEnvelope,
  HealthResponse,
  PresetQuery,
  PresetsResponse,
  ReportRequest,
  ReportResponse,
  RollbackResponse,
  SchemaContext,
  SeedStats,
} from './types';

export class ApiRequestError extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = 'ApiRequestError';
    this.status = status;
    this.code = code;
  }
}

export interface ApiClientOptions {
  baseUrl?: string;
  fetchImpl?: typeof fetch;
}

function isErrorEnvelope(value: unknown): value is ErrorEnvelope {
  if (typeof value !== 'object' || value === null || !('error' in value)) {
    return false;
  }
  const inner = (value as { error?: { code?: unknown; message?: unknown } }).error;
  return typeof inner?.code === 'string' && typeof inner?.message === 'string';
}

export function createApiClient(options: ApiClientOptions = {}) {
  const defaultBase =
    (typeof import.meta !== 'undefined' && import.meta.env?.VITE_API_BASE_URL) || '';
  const baseUrl = (options.baseUrl ?? defaultBase).replace(/\/+$/, '');
  const fetchImpl = options.fetchImpl ?? fetch;

  async function request<T>(path: string, init: RequestInit): Promise<T> {
    let response: Response;
    let text: string;
    try {
      response = await fetchImpl(`${baseUrl}${path}`, init);
      text = await response.text();
    } catch (err) {
      throw new ApiRequestError(0, 'network_error', err instanceof Error ? err.message : String(err));
    }

    let parsed: unknown = null;
    if (text.trim()) {
      try {
        parsed = JSON.parse(text);
      } catch {
        parsed = null;
      }
    }

    if (!response.ok) {
      if (isErrorEnvelope(parsed)) {
        throw new ApiRequestError(response.status, parsed.error.code, parsed.error.message);
      }
      const trimmed = text.trim();
      const message = !trimmed || trimmed.startsWith('<') ? `HTTP ${response.status}` : trimmed;
      throw new ApiRequestError(response.status, 'http_error', message);
    }

    if (parsed === null) {
      throw new ApiRequestError(response.status, 'http_error', 'Invalid or empty JSON response');
    }
    return parsed as T;
  }

  const postJson = <T>(path: string, body: unknown) =>
    request<T>(path, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Accept: 'application/json' },
      body: JSON.stringify(body),
    });

  return {
    getHealth: () => request<HealthResponse>('/api/v1/health', { method: 'GET' }),
    getPresets: async (): Promise<PresetQuery[]> => {
      const data = await request<PresetsResponse>('/api/v1/presets', { method: 'GET' });
      return data.presets;
    },
    getSchema: () => request<SchemaContext>('/api/v1/schema', { method: 'GET' }),
    analyze: (req: AnalyzeRequest) => postJson<AnalysisResult>('/api/v1/analyze', req),
    benchmark: (req: BenchmarkRequest) => postJson<BenchmarkReport>('/api/v1/benchmark', req),
    rollback: () => request<RollbackResponse>('/api/v1/rollback', { method: 'POST' }),
    seed: () => request<SeedStats>('/api/v1/seed', { method: 'POST' }),
    exportReport: (req: ReportRequest) => postJson<ReportResponse>('/api/v1/report', req),
  };
}
