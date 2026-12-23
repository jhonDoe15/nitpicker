import { describe, expect, it, vi } from 'vitest';
import { checkerTypescript, withoutDelay } from './watch-delays.mts';

describe('the watch delays of the mutation type checker', () => {
  it('runs a delayed rebuild without its delay and keeps its arguments', () => {
    const schedule = vi.fn();
    const rebuild = vi.fn();

    withoutDelay(schedule)(rebuild, 250, 'state');

    expect(schedule).toHaveBeenCalledWith(rebuild, 0, 'state');
  });

  it('shortens them in a process that preloads the entry file', async () => {
    const system = checkerTypescript();
    const original = system.setTimeout;

    await import('./watch-delays-main.mts');

    expect(system.setTimeout).not.toBe(original);
    Object.assign(system, { setTimeout: original });
  });
});
