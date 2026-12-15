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

export interface ApiClient {
  getHealth(): Promise<HealthResponse>;
  getPresets(): Promise<PresetQuery[]>;
  getSchema(): Promise<SchemaContext>;
  analyze(req: AnalyzeRequest): Promise<AnalysisResult>;
  benchmark(req: BenchmarkRequest): Promise<BenchmarkReport>;
  rollback(): Promise<RollbackResponse>;
  seed(): Promise<SeedStats>;
  exportReport(req: ReportRequest): Promise<ReportResponse>;
}

function isErrorEnvelope(value: unknown): value is ErrorEnvelope {
  if (typeof value !== 'object' || value === null || !('error' in value)) {
    return false;
  }
  const inner = (value as { error: unknown }).error;
  return (
    typeof inner === 'object' &&
    inner !== null &&
    typeof (inner as { code?: unknown }).code === 'string' &&
    typeof (inner as { message?: unknown }).message === 'string'
  );
}

function defaultBaseUrl(): string {
  return (typeof import.meta !== 'undefined' && import.meta.env?.VITE_API_BASE_URL) || '';
}

export function createApiClient(options: ApiClientOptions = {}): ApiClient {
  const baseUrl = (options.baseUrl ?? defaultBaseUrl()).replace(/\/+$/, '');
  const fetchImpl = options.fetchImpl ?? fetch;

  async function request<T>(path: string, init: RequestInit): Promise<T> {
    let response: Response;
    let rawText: string;
    try {
      response = await fetchImpl(`${baseUrl}${path}`, init);
      rawText = await response.text();
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      throw new ApiRequestError(0, 'network_error', message);
    }

    let parsed: unknown = null;
    if (rawText.trim().length > 0) {
      try {
        parsed = JSON.parse(rawText);
      } catch {
        parsed = null;
      }
    }

    if (!response.ok) {
      if (isErrorEnvelope(parsed)) {
        throw new ApiRequestError(response.status, parsed.error.code, parsed.error.message);
      }
      const fallbackMsg = rawText.trim() || `HTTP ${response.status}`;
      throw new ApiRequestError(response.status, 'http_error', fallbackMsg);
    }

    if (parsed === null) {
      throw new ApiRequestError(response.status, 'http_error', 'Invalid or empty JSON response');
    }

    return parsed as T;
  }

  return {
    getHealth: () =>
      request<HealthResponse>('/api/v1/health', {
        method: 'GET',
        headers: { Accept: 'application/json' },
      }),

    getPresets: async () => {
      const data = await request<PresetsResponse>('/api/v1/presets', {
        method: 'GET',
        headers: { Accept: 'application/json' },
      });
      return data.presets;
    },

    getSchema: () =>
      request<SchemaContext>('/api/v1/schema', {
        method: 'GET',
        headers: { Accept: 'application/json' },
      }),

    analyze: (req) =>
      request<AnalysisResult>('/api/v1/analyze', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'application/json',
        },
        body: JSON.stringify(req),
      }),

    benchmark: (req) =>
      request<BenchmarkReport>('/api/v1/benchmark', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'application/json',
        },
        body: JSON.stringify(req),
      }),

    rollback: () =>
      request<RollbackResponse>('/api/v1/rollback', {
        method: 'POST',
        headers: { Accept: 'application/json' },
      }),

    seed: () =>
      request<SeedStats>('/api/v1/seed', {
        method: 'POST',
        headers: { Accept: 'application/json' },
      }),

    exportReport: (req) =>
      request<ReportResponse>('/api/v1/report', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'application/json',
        },
        body: JSON.stringify(req),
      }),
  };
}
