import { describe, it, vi } from 'vitest';

describe.concurrent('x', () => {
  it('a', async () => {
    vi.toString();
    vi.constructor();
    vi.hasOwnProperty('a');
    vi.valueOf();
    vi['__proto__']();
    vi.useFakeTimers();
  });
  it('b', async () => {});
});
