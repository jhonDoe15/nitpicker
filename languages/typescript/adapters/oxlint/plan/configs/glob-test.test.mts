import { createRequire } from 'node:module';
import { describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { classOf, globSet } from './glob-test.mts';

const eslintRequire = createRequire(createRequire(import.meta.url).resolve('eslint'));
const minimatchModule: unknown = createRequire(eslintRequire.resolve('@eslint/config-array'))(
  'minimatch',
);

const GLOBS = [
  '**',
  '**/*',
  '*',
  '*.ts',
  'src/**',
  'src/**/*',
  'src/*',
  'src/a.ts',
  'src/**/*.{ts,tsx}',
  'src/**/**.ts',
  '**/*.{test,spec}.ts',
  '**/__tests__/**',
  'src/**/{a,b}.ts',
  '{src,lib}/**',
  '{src/deep,lib}/**',
  '**/{**,a}',
  '**/x{y,}',
  './src/**',
  'src/../lib/**',
  '#src/**',
  '!src/**',
  '!!src/**',
  '!#src/**',
  '!src/**/*.ts',
  'src/@(a|b).ts',
  'src/[ab].ts',
];

const PATHS = [
  'a.ts',
  '.ts',
  'src',
  'src/',
  'src/a.ts',
  'src/a.test.ts',
  'src/.a.ts',
  'src/deep/',
  'src/deep/a.tsx',
  'src/deep/__tests__/a',
  'src/deep/x',
  'src/deep/xy',
  'src2/a.ts',
  'lib/b.ts',
  '#src/a.ts',
];

function answersOf(glob: string, options: object) {
  const matches: unknown = fieldOf(minimatchModule, 'minimatch');
  if (typeof matches !== 'function') {
    throw new TypeError('minimatch does not load');
  }
  return PATHS.filter((file) => Reflect.apply(matches, undefined, [file, glob, options]) === true);
}

describe('glob tests on the minimatch ESLint uses', () => {
  it.each(GLOBS)('answer for %s as minimatch does', (glob) => {
    const globs = globSet();
    const { hit, flipped } = globs.tests(glob);

    expect(PATHS.filter((file) => hit(globs.path(file)))).toStrictEqual(
      answersOf(glob, { dot: true }),
    );
    expect(PATHS.filter((file) => flipped(globs.path(file)))).toStrictEqual(
      answersOf(glob, { dot: true, flipNegate: true }),
    );
  });

  it('puts paths in one class only when every glob answers alike', () => {
    const globs = globSet();
    globs.tests('src/**/*.ts');
    globs.tests('src/@(a|b).ts');
    const classes = ['src/x.ts', 'src/deep/y.ts', 'src/a.ts', 'src/x.js', 'lib/x.ts'].map((file) =>
      classOf(globs.path(file)),
    );

    expect(classes[0]).toBe(classes[1]);
    expect(new Set(classes).size).toBe(4);
  });

  it('says so when that minimatch has no Minimatch class', async () => {
    vi.resetModules();
    vi.doMock('node:module', async (importOriginal) => {
      const actual = await importOriginal<typeof import('node:module')>();
      return Object.assign({}, actual, {
        createRequire: (from: string | URL) => {
          const real = actual.createRequire(from);
          return Object.assign((id: string): unknown => (id === 'minimatch' ? {} : real(id)), real);
        },
      });
    });
    const mocked = await import('./glob-test.mts');
    vi.doUnmock('node:module');

    expect(() => mocked.globSet().tests('src/**')).toThrow('minimatch is not available');
  });
});
