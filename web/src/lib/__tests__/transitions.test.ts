import { afterEach, describe, expect, it, vi } from 'vitest';
import { runViewTransition } from '../transitions';

describe('runViewTransition helper', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('executes update directly when document.startViewTransition is unavailable', async () => {
    vi.stubGlobal('document', {});
    vi.stubGlobal('window', {
      matchMedia: () => ({ matches: false }),
    });

    let ran = false;
    await runViewTransition(() => {
      ran = true;
    });
    expect(ran).toBe(true);
  });

  it('bypasses startViewTransition when prefers-reduced-motion is enabled', async () => {
    const startViewTransition = vi.fn();
    vi.stubGlobal('document', { startViewTransition });
    vi.stubGlobal('window', {
      matchMedia: () => ({ matches: true }),
    });

    let count = 0;
    await runViewTransition(() => {
      count += 1;
    });

    expect(count).toBe(1);
    expect(startViewTransition).not.toHaveBeenCalled();
  });

  it('invokes document.startViewTransition when supported and motion is allowed', async () => {
    let executed = false;
    const startViewTransition = vi.fn((cb: () => void | Promise<void>) => {
      const done = Promise.resolve(cb());
      return {
        finished: done,
        ready: done,
        updateCallbackDone: done,
      };
    });

    vi.stubGlobal('document', { startViewTransition });
    vi.stubGlobal('window', {
      matchMedia: () => ({ matches: false }),
    });

    await runViewTransition(() => {
      executed = true;
    });

    expect(startViewTransition).toHaveBeenCalledTimes(1);
    expect(executed).toBe(true);
  });
});
