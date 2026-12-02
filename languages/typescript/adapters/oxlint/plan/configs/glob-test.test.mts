import { describe, expect, it, vi } from 'vitest';

vi.mock('node:module', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:module')>();
  return Object.assign({}, actual, {
    createRequire: (from: string | URL) => {
      const real = actual.createRequire(from);
      return Object.assign((id: string): unknown => (id === 'minimatch' ? {} : real(id)), real);
    },
  });
});

const { globPath, globTests } = await import('./glob-test.mts');

const SAMPLE_PATH = 'src/a.ts';

describe('glob tests on the minimatch ESLint uses', () => {
  it('says so when that minimatch has no Minimatch class', () => {
    expect(() => globTests('src/**')).toThrow('minimatch is not available');
  });

  it('wraps a path as the text the tests read', () => {
    expect(globPath(SAMPLE_PATH)).toStrictEqual({ text: SAMPLE_PATH });
  });
});
