import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { matchesPathGlob } from './path-glob.mts';

const PATTERNS = [
  '**/node_modules/**',
  '**/.*/**',
  '**/*.d.ts',
  '**/*.{test,spec}.{ts,tsx}',
  '**/{actual,expected}.*',
  '**/*.test/{a,b}.js',
  '**/__fixtures__/**/*',
  '**/.stryker-tmp/**',
  'babel.config.*',
  '.*rc.{js,cjs,json}',
  'jest.setup.*',
  'out/**',
  './dist/**',
  'a/../lib/**',
  'src/**/*.ts',
  'src/?.ts',
  'Docs/**',
  '**/[ab].ts',
  '**/@(a|b).ts',
  '**/{1..3}.ts',
  '**/a{b,c{d,e}}f',
  '**',
  '*',
  'x\\y',
  '!a',
  '#a',
  '..?b/..',
  '*Σ',
  '#/{..,b}',
  'b/b/..{,}',
];

const VALUES = [
  'node_modules/x',
  'a/node_modules/b/c.ts',
  '.git/x',
  'a/.hidden/b',
  'a.b/c',
  'types.d.ts',
  'a/b.test.ts',
  'a/actual.js',
  'x.test/a.js',
  '__fixtures__/a',
  '.stryker-tmp/a',
  'babel.config.js',
  '.eslintrc.json',
  'jest.setup.ts',
  'out/a',
  'dist/a',
  'lib/a',
  'src/a.ts',
  'src/deep/a.ts',
  'docs/a',
  'Docs/a',
  'a.ts',
  '1.ts',
  'abf',
  'acef',
  'x/y',
  '!a',
  '#a',
  '///',
  'aΣ',
  'b',
  '',
];

afterEach(() => {
  vi.restoreAllMocks();
});

describe('matchesPathGlob', () => {
  it('answers as path.matchesGlob does for every pattern and path', () => {
    const differing = PATTERNS.flatMap((pattern) =>
      VALUES.filter(
        (value) => matchesPathGlob(value, pattern) !== path.posix.matchesGlob(value, pattern),
      ).map((value) => [pattern, value]),
    );

    expect(differing).toEqual([]);
  });

  it('compiles no pattern for a path that lacks its plain text', () => {
    const compiled = vi.spyOn(path.posix, 'matchesGlob');

    const matched = ['src/a.ts', 'a/node_modules/b'].map((value) =>
      matchesPathGlob(value, '**/node_modules/**'),
    );

    expect(matched).toEqual([false, true]);
    expect(compiled.mock.calls).toEqual([['a/node_modules/b', '**/node_modules/**']]);
  });
});
