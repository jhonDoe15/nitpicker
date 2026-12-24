import { describe, expect, it } from 'vitest';
import { textsOf } from '../../../../../shared/values/readers.mts';
import { resolveLayoutFor } from '../../layout.mts';
import { layoutKnipProductionConfig, testFileEntryGlobs } from './production-config.mts';

const CODE = '{ts,tsx,mts,cts,js,jsx,mjs,cjs}';
const TEST_RUNNERS = [
  'ava',
  'cucumber',
  'cypress',
  'jest',
  'karma',
  'mocha',
  'playwright',
  'playwright-ct',
  'playwright-test',
  'rstest',
  'vitest',
  'webdriver-io',
];

describe('the knip config without tests', () => {
  it.each([
    'vitest.config.ts',
    'vitest.workspace.ts',
    'jest.config.ts',
    'jest.config.cjs',
    'src/main/jest.config.mts',
    '.mocharc.cjs',
    '.mocharc.yml',
  ])('leaves the %s test runner config out of the entries', (file) => {
    const layout = resolveLayoutFor({ layout: { sourceRoots: ['src/main'] } });

    const config = layoutKnipProductionConfig(
      { entry: ['src/main/main.ts', file], project: [] },
      layout,
    );

    expect(config['entry']).toEqual(['src/main/main.ts', 'server.js']);
  });

  it('keeps the other entries and config and leaves tests, stories and runner configs out', () => {
    const layout = resolveLayoutFor({ layout: { sourceRoots: ['src/main'] } });
    const config = layoutKnipProductionConfig(
      {
        entry: [
          'src/main/main.ts',
          'scripts/*.ts',
          'vitest.config.ts',
          'test/support.ts',
          `src/main/**/*.{test,spec}.${CODE}`,
          '**/__mocks__/**',
        ],
        project: ['src/main/**'],
        ignore: ['x'],
        vite: true,
      },
      layout,
    );

    expect(config).toEqual({
      ...Object.fromEntries(TEST_RUNNERS.map((plugin) => [plugin, false])),
      node: false,
      entry: ['src/main/main.ts', 'scripts/*.ts', 'server.js'],
      project: [
        'src/main/**',
        `!test/**/*.${CODE}`,
        `!tests/**/*.${CODE}`,
        `!__tests__/**/*.${CODE}`,
        `!e2e/**/*.${CODE}`,
        `!src/main/**/*.{test,spec}.${CODE}`,
        `!src/main/**/*.e2e-spec.${CODE}`,
        '!src/main/**/__tests__/**',
        '!src/main/**/__mocks__/**',
        `!**/*.{stories,story}.${CODE}`,
        '!**/__mocks__/**',
        `!**/{setupTests,setup-tests,test-setup,jest.setup,vitest.setup}.${CODE}`,
        '!**/jest*.config.*',
        '!**/vitest*.config.*',
        '!**/vitest.workspace.*',
        '!**/.mocharc.*',
      ],
      ignore: ['x'],
      vite: true,
    });
  });

  it('takes the tests out of the per-workspace configs a project brings', () => {
    const layout = resolveLayoutFor({ layout: { sourceRoots: ['src/main'] } });
    const config = layoutKnipProductionConfig(
      {
        entry: ['src/main/main.ts'],
        project: ['src/main/**'],
        workspaces: {
          'packages/lib': { entry: ['src/index.ts', 'vitest.config.ts'], vitest: true },
          'packages/app': { entry: 'src/app.ts', project: 'src/**' },
        },
      },
      layout,
    );

    expect(config['workspaces']).toEqual({
      'packages/lib': { entry: ['src/index.ts'] },
      'packages/app': {
        entry: ['src/app.ts'],
        project: ['src/**', ...textsOf(config['project']).slice(1)],
      },
    });
  });
});

describe('the entries that are test files', () => {
  const given = {
    testRoots: ['test'],
    testGlobs: ['test/**'],
    sourceTestDirectoryGlobs: ['src/**/__tests__/**'],
  };

  it('start with the runnable test files, when the layout lists them, and leave out duplicates', () => {
    const runnable = ['test/**/*.test.ts', 'src/**/__tests__/**'];
    const withRunnable = testFileEntryGlobs({ ...given, runnableTestGlobs: runnable });
    const withoutRunnable = testFileEntryGlobs(given);

    expect(withRunnable.slice(0, 2)).toEqual(runnable);
    expect(withoutRunnable[0]).toBe('src/**/__tests__/**');
    expect(withRunnable.length).toBe(withoutRunnable.length + 1);
  });

  it('keeps a workspace config that names no entry as it is', () => {
    const layout = resolveLayoutFor({ layout: {} });
    const config = layoutKnipProductionConfig(
      { entry: [], project: [], workspaces: { 'packages/lib': { ignore: ['x'] } } },
      layout,
    );

    expect(config['workspaces']).toEqual({ 'packages/lib': { ignore: ['x'] } });
  });
});
