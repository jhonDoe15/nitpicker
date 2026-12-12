import { describe, expect, it } from 'vitest';
import {
  DEFAULT_ENVIRONMENT,
  environmentsFromConfig,
  testFilesFromConfig,
} from './environments.mts';

const projectRoot = '/work/app';

describe('environmentsFromConfig', () => {
  it.each([
    ['an empty config', {}, { environment: DEFAULT_ENVIRONMENT, scopes: [] }],
    ['no test options', { test: {} }, { environment: DEFAULT_ENVIRONMENT, scopes: [] }],
    ['jsdom', { test: { environment: 'jsdom' } }, { environment: 'jsdom', scopes: [] }],
    ['happy-dom', { test: { environment: 'happy-dom' } }, { environment: 'happy-dom', scopes: [] }],
    [
      'a computed environment',
      { test: { environment: 1 } },
      { environment: undefined, scopes: [] },
    ],
    [
      'browser mode',
      { test: { environment: 'jsdom', browser: { enabled: true } } },
      { environment: undefined, scopes: [] },
    ],
    ['an unreadable config', 'config', { environment: DEFAULT_ENVIRONMENT, scopes: [] }],
    [
      'per-file environmentMatchGlobs',
      { test: { environment: 'jsdom', environmentMatchGlobs: [['**/*.node.test.ts', 'node']] } },
      { environment: undefined, scopes: [] },
    ],
    [
      'a test.workspace list',
      {
        test: { environment: 'jsdom', workspace: [{ test: { environment: DEFAULT_ENVIRONMENT } }] },
      },
      { environment: undefined, scopes: [] },
    ],
  ])('reads %s', (_name, config, expected) => {
    expect(environmentsFromConfig(config, projectRoot)).toEqual(expected);
  });

  it('resolves setup files against the project and keeps package entries', () => {
    expect(
      environmentsFromConfig(
        {
          test: { environment: 'jsdom', setupFiles: ['./setup.ts', 'test/dom.ts', '@acme/setup'] },
        },
        projectRoot,
      ),
    ).toEqual({
      environment: 'jsdom',
      scopes: [],
      setupFiles: ['/work/app/setup.ts', '/work/app/test/dom.ts', '@acme/setup'],
    });
    expect(
      environmentsFromConfig({ test: { setupFiles: '/abs/setup.ts' } }, projectRoot).setupFiles,
    ).toEqual(['/abs/setup.ts']);
  });

  it('gives a project its own setup files plus the inherited ones', () => {
    const config = {
      test: {
        environment: 'jsdom',
        setupFiles: './root-setup.ts',
        projects: [
          { extends: true, test: { include: ['ui/**/*.test.ts'], setupFiles: ['./ui-setup.ts'] } },
          { root: 'server', test: { include: ['**/*.test.ts'], environment: DEFAULT_ENVIRONMENT } },
        ],
      },
    };
    expect(environmentsFromConfig(config, projectRoot).scopes).toEqual([
      { files: ['server/**/*.test.ts'], ignores: [], environment: DEFAULT_ENVIRONMENT },
      {
        files: ['ui/**/*.test.ts'],
        ignores: [],
        environment: 'jsdom',
        setupFiles: ['/work/app/root-setup.ts', '/work/app/ui-setup.ts'],
      },
    ]);
  });

  it('maps inline projects to scopes and leaves files outside them unknown', () => {
    const config = {
      test: {
        environment: 'jsdom',
        projects: [
          { extends: true, test: { name: 'inherits', include: ['src/ui/**/*.test.tsx'] } },
          { test: { name: 'plain', include: ['src/core/**/*.test.ts'] } },
          {
            test: { name: 'explicit', include: ['src/web/**/*.test.ts'], environment: 'happy-dom' },
          },
          {
            extends: './shared.config.ts',
            test: { name: 'shared', include: ['src/x/**/*.test.ts'] },
          },
          { test: { name: 'default include' } },
          'packages/*',
        ],
      },
    };
    expect(environmentsFromConfig(config, projectRoot)).toEqual({
      environment: undefined,
      scopes: [
        { files: ['src/core/**/*.test.ts'], ignores: [], environment: DEFAULT_ENVIRONMENT },
        { files: ['src/x/**/*.test.ts'], ignores: [], environment: undefined },
        { files: ['src/ui/**/*.test.tsx'], ignores: [], environment: 'jsdom' },
        { files: ['src/web/**/*.test.ts'], ignores: [], environment: 'happy-dom' },
      ],
    });
  });

  it('prefixes a project include and exclude with its dir or root and keeps DOM projects last', () => {
    const config = {
      test: {
        projects: [
          {
            test: {
              dir: 'packages/ui',
              include: ['**/*.test.ts'],
              exclude: ['e2e/**'],
              environment: 'jsdom',
            },
          },
          { root: './packages/api', test: { include: ['./src/**/*.test.ts'] } },
          { test: { root: '/work/app/packages/cli', include: ['*.test.ts'] } },
          { test: { dir: '../elsewhere', include: ['*.test.ts'] } },
        ],
      },
    };
    expect(environmentsFromConfig(config, projectRoot).scopes).toEqual([
      { files: ['packages/api/src/**/*.test.ts'], ignores: [], environment: DEFAULT_ENVIRONMENT },
      { files: ['packages/cli/*.test.ts'], ignores: [], environment: DEFAULT_ENVIRONMENT },
      {
        files: ['packages/ui/**/*.test.ts'],
        ignores: ['packages/ui/e2e/**'],
        environment: 'jsdom',
      },
    ]);
  });
});

describe('testFilesFromConfig', () => {
  it.each([
    ['an unreadable config', 'config'],
    ['a config without test options', {}],
    ['unreadable test options', { test: 'x' }],
  ])('finds no test files in %s', (_name, config) => {
    expect(testFilesFromConfig(config, projectRoot)).toEqual({ include: [], exclude: [] });
  });

  it('adds the patterns of every project to the root ones and drops non-text lists', () => {
    const config = {
      test: {
        include: ['root/*.test.ts'],
        exclude: [1],
        projects: [
          { test: { dir: 'ui', include: ['*.test.ts'], exclude: ['e2e/**'] } },
          { test: { dir: '../out', include: ['*.test.ts'] } },
          { test: { dir: 7, include: ['*.test.ts'] } },
          { test: 'x' },
          { root: 'y' },
          'packages/*',
        ],
      },
    };
    expect(testFilesFromConfig(config, projectRoot)).toEqual({
      include: ['root/*.test.ts', 'ui/*.test.ts'],
      exclude: ['ui/e2e/**'],
    });
  });
});
