import { describe, expect, it, vi } from 'vitest';
import { ApiRequestError, createApiClient } from '../api';
import type { AnalysisResult, BenchmarkReport, PresetQuery, SchemaContext } from '../types';

function jsonResponse(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { 'Content-Type': 'application/json' },
  });
}

const samplePlan = {
  execution_time_ms: 42.5,
  planning_time_ms: 0.4,
  total_cost: 1800,
  startup_cost: 0,
  actual_rows: 50,
  shared_hit_blocks: 120,
  shared_read_blocks: 340,
  scan_types: ['Seq Scan'],
  raw_plan: [{ Plan: { 'Node Type': 'Seq Scan' } }],
};

const sampleAnalysis: AnalysisResult = {
  query: 'SELECT 1;',
  baseline: samplePlan,
  recommendation: {
    lang: 'fa',
    provider_used: 'ollama (qwen2.5-coder:7b)',
    bottleneck_summary: 'Sequential scan detected',
    suggested_indexes: [
      {
        name: 'idx_opt_orders_status',
        table: 'orders',
        ddl: 'CREATE INDEX IF NOT EXISTS idx_opt_orders_status ON orders (status);',
        rationale: 'Covers status equality filter',
      },
    ],
    optimized_query: null,
  },
};

const sampleBenchmark: BenchmarkReport = {
  query: 'SELECT 1;',
  applied_indexes: sampleAnalysis.recommendation.suggested_indexes,
  before: samplePlan,
  after: { ...samplePlan, execution_time_ms: 1.5, scan_types: ['Index Scan'] },
  speedup: {
    execution_time_speedup: 28.33,
    execution_time_reduction_pct: 96.47,
    cost_reduction_pct: 90.0,
    shared_read_reduction_pct: 95.0,
  },
  optimized_query: null,
  after_optimized: null,
  optimized_speedup: null,
};

describe('createApiClient', () => {
  it('calls all 8 /api/v1 endpoints with normalized baseUrl and returns parsed DTOs', async () => {
    const preset: PresetQuery = {
      id: 'p1',
      title: 'Preset 1',
      description: 'Slow query',
      sql: 'SELECT 1;',
    };
    const schema: SchemaContext = { tables: [] };

    const fetchMock = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(
        jsonResponse({
          status: 'ok',
          db_connected: true,
          db_detail: 'Connected',
          llm_provider: 'auto',
          llm_status: 'auto (ollama)',
        }),
      )
      .mockResolvedValueOnce(jsonResponse({ presets: [preset] }))
      .mockResolvedValueOnce(jsonResponse(schema))
      .mockResolvedValueOnce(jsonResponse(sampleAnalysis))
      .mockResolvedValueOnce(jsonResponse(sampleBenchmark))
      .mockResolvedValueOnce(jsonResponse({ dropped_indexes: ['idx_opt_orders_status'] }))
      .mockResolvedValueOnce(
        jsonResponse({
          customers: 20000,
          products: 10000,
          orders: 80000,
          order_items: 120000,
          total_rows: 230000,
          elapsed_ms: 950,
        }),
      )
      .mockResolvedValueOnce(
        jsonResponse({ filename: 'index-pilot-20261214-fa.md', markdown: '# گزارش' }),
      );

    const api = createApiClient({
      baseUrl: 'http://127.0.0.1:8080///',
      fetchImpl: fetchMock,
    });

    const health = await api.getHealth();
    const presets = await api.getPresets();
    const loadedSchema = await api.getSchema();
    const analysis = await api.analyze({ sql: 'SELECT 1;', lang: 'fa' });
    const benchmark = await api.benchmark({
      sql: 'SELECT 1;',
      indexes: sampleAnalysis.recommendation.suggested_indexes,
      optimized_query: null,
    });
    const rollback = await api.rollback();
    const seed = await api.seed();
    const report = await api.exportReport({
      analysis: sampleAnalysis,
      benchmark: sampleBenchmark,
      lang: 'fa',
    });

    expect(health.db_connected).toBe(true);
    expect(presets).toEqual([preset]);
    expect(loadedSchema).toEqual(schema);
    expect(analysis.recommendation.lang).toBe('fa');
    expect(benchmark.speedup.execution_time_speedup).toBe(28.33);
    expect(rollback.dropped_indexes).toEqual(['idx_opt_orders_status']);
    expect(seed.total_rows).toBe(230000);
    expect(report.filename).toBe('index-pilot-20261214-fa.md');

    expect(fetchMock).toHaveBeenNthCalledWith(
      1,
      'http://127.0.0.1:8080/api/v1/health',
      expect.objectContaining({ method: 'GET' }),
    );
    expect(fetchMock).toHaveBeenNthCalledWith(
      4,
      'http://127.0.0.1:8080/api/v1/analyze',
      expect.objectContaining({
        method: 'POST',
        headers: expect.objectContaining({ 'Content-Type': 'application/json' }),
        body: JSON.stringify({ sql: 'SELECT 1;', lang: 'fa' }),
      }),
    );
    expect(fetchMock).toHaveBeenNthCalledWith(
      6,
      'http://127.0.0.1:8080/api/v1/rollback',
      expect.objectContaining({ method: 'POST' }),
    );
  });

  it('decodes backend ErrorEnvelope JSON responses into typed ApiRequestError', async () => {
    for (const [status, code, message] of [
      [400, 'unsafe_query', 'DROP blocked'],
      [409, 'operation_in_progress', 'busy'],
      [502, 'llm_parse_error', 'bad json'],
      [503, 'llm_unavailable', 'ollama offline'],
    ] as const) {
      const fetchMock = vi
        .fn<typeof fetch>()
        .mockResolvedValueOnce(jsonResponse({ error: { code, message } }, status));
      const api = createApiClient({ baseUrl: '', fetchImpl: fetchMock });

      await expect(api.analyze({ sql: 'DROP TABLE orders;', lang: 'en' })).rejects.toMatchObject({
        name: 'ApiRequestError',
        status,
        code,
        message,
      });
    }
  });

  it('falls back to http_error for non-JSON error responses and network_error on fetch rejection', async () => {
    const htmlErrFetch = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(new Response('Bad Gateway Proxy Error', { status: 502 }));
    const htmlApi = createApiClient({ baseUrl: '', fetchImpl: htmlErrFetch });

    await expect(htmlApi.getSchema()).rejects.toEqual(
      new ApiRequestError(502, 'http_error', 'Bad Gateway Proxy Error'),
    );

    const networkErrFetch = vi.fn<typeof fetch>().mockRejectedValueOnce(new TypeError('Failed to fetch'));
    const netApi = createApiClient({ baseUrl: '', fetchImpl: networkErrFetch });

    await expect(netApi.getHealth()).rejects.toMatchObject({
      name: 'ApiRequestError',
      status: 0,
      code: 'network_error',
    });
  });

  it('throws http_error on non-JSON or empty 200 OK responses and network_error on stream read failure', async () => {
    const htmlOkFetch = vi
      .fn<typeof fetch>()
      .mockResolvedValueOnce(new Response('<html><body>SPA fallback</body></html>', { status: 200 }));
    const htmlOkApi = createApiClient({ baseUrl: '', fetchImpl: htmlOkFetch });

    await expect(htmlOkApi.getHealth()).rejects.toEqual(
      new ApiRequestError(200, 'http_error', 'Invalid or empty JSON response'),
    );

    const emptyOkFetch = vi.fn<typeof fetch>().mockResolvedValueOnce(new Response('   ', { status: 200 }));
    const emptyOkApi = createApiClient({ baseUrl: '', fetchImpl: emptyOkFetch });

    await expect(emptyOkApi.getPresets()).rejects.toEqual(
      new ApiRequestError(200, 'http_error', 'Invalid or empty JSON response'),
    );

    const brokenResponse = new Response('partial', { status: 200 });
    vi.spyOn(brokenResponse, 'text').mockRejectedValueOnce(new TypeError('Stream aborted'));
    const streamErrFetch = vi.fn<typeof fetch>().mockResolvedValueOnce(brokenResponse);
    const streamErrApi = createApiClient({ baseUrl: '', fetchImpl: streamErrFetch });

    await expect(streamErrApi.getSchema()).rejects.toMatchObject({
      name: 'ApiRequestError',
      status: 0,
      code: 'network_error',
      message: 'Stream aborted',
    });
  });
});
