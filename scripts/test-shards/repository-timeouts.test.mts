import { describe, expect, it, vi } from 'vitest';

const applied = vi.hoisted(() => vi.fn<(config: unknown, file: { file: string }) => void>());

vi.mock('../../languages/typescript/adapters/test-runners/vitest/test-timeouts-setup.mts', () => ({
  applyVitestTimeouts: (
    config: unknown,
    file: { file: string },
    set: (settings: object) => void,
  ) => {
    applied(config, file);
    set({});
  },
}));

describe("the end-to-end suites' timeouts", () => {
  it.each([
    ['the running test file', {}, /repository-timeouts\.test\.mts$/u],
    ['no file when Vitest names none', { testPath: undefined }, /^$/u],
  ])('are applied to %s', async (_case, state, file) => {
    vi.resetModules();
    applied.mockClear();
    const real = expect.getState();
    const spy = vi.spyOn(expect, 'getState').mockReturnValue({ ...real, ...state } as typeof real);

    await import('./repository-timeouts.mts');
    spy.mockRestore();

    expect(applied).toHaveBeenCalledExactlyOnceWith(
      expect.anything(),
      expect.objectContaining({ file: expect.stringMatching(file) as string }),
    );
  });
});
