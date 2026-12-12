import { afterEach, describe, it, vi } from 'vitest';

describe('restored in hooks', () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it('a', () => {
    vi.useFakeTimers();
  });

  it('b', () => {
    vi.stubGlobal('fetch', vi.fn());
    vi.stubEnv('MODE', 'test');
    vi.setSystemTime(0);
  });
});
