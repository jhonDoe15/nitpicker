import { afterEach, describe, it, vi } from 'vitest';

vi.useFakeTimers();
vi.useFakeTimers({ now: 0 });

describe('suite', () => {
  vi.stubEnv('MODE', 'test');
  vi.stubEnv('OTHER', 'x');
  vi.stubGlobal('fetch', vi.fn());

  it('works', () => {
    vi.useFakeTimers();
  });
});
