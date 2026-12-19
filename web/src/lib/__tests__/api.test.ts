import { describe, expect, it } from 'vitest';
import { ApiRequestError, createApiClient } from '../api';

describe('createApiClient', () => {
  it('unwraps presets response', async () => {
    const mockFetch = async () =>
      new Response(JSON.stringify({ presets: [{ id: 'p1', title: 'P1', description: '', sql: 'SELECT 1' }] }), {
        status: 200,
      });
    const api = createApiClient({ fetchImpl: mockFetch });
    const presets = await api.getPresets();
    expect(presets).toHaveLength(1);
    expect(presets[0].id).toBe('p1');
  });

  it('throws ApiRequestError with server error envelope', async () => {
    const mockFetch = async () =>
      new Response(JSON.stringify({ error: { code: 'unsafe_query', message: 'no DELETE' } }), {
        status: 400,
      });
    const api = createApiClient({ fetchImpl: mockFetch });
    await expect(api.analyze({ sql: 'DELETE FROM orders' })).rejects.toMatchObject({
      name: 'ApiRequestError',
      status: 400,
      code: 'unsafe_query',
    });
  });

  it('throws network_error when fetch fails', async () => {
    const mockFetch = async () => {
      throw new Error('offline');
    };
    const api = createApiClient({ fetchImpl: mockFetch });
    await expect(api.getHealth()).rejects.toBeInstanceOf(ApiRequestError);
  });
});
