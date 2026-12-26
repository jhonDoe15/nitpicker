import { describe, expect, it, onTestFinished, vi } from 'vitest';
import { checkerTypescript, removeWatchDelays, withoutDelay } from './watch-delays.mts';
import type * as NodeModule from 'node:module';

const loaded = vi.hoisted((): { api: unknown } => ({ api: undefined }));

vi.mock('node:module', async (importOriginal) => {
  const actual = await importOriginal<typeof NodeModule>();
  return {
    createRequire: (from: string) => {
      const load = actual.createRequire(from);
      return (name: string): unknown => loaded.api ?? load(name);
    },
  };
});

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
    onTestFinished(() => {
      Object.assign(system, { setTimeout: original });
    });

    await import('./watch-delays-main.mts');

    expect(system.setTimeout).not.toBe(original);
  });

  it('leaves a TypeScript without timers as it is', () => {
    const system = checkerTypescript();
    const original = system.setTimeout;
    onTestFinished(() => {
      Object.assign(system, { setTimeout: original });
    });
    Object.assign(system, { setTimeout: undefined });

    removeWatchDelays();

    expect(system.setTimeout).toBeUndefined();
  });

  it('refuses a checker whose TypeScript API does not load', () => {
    onTestFinished(() => {
      loaded.api = undefined;
    });
    loaded.api = {};

    expect(checkerTypescript).toThrow("The TypeScript API of Stryker's checker does not load");
  });
});
