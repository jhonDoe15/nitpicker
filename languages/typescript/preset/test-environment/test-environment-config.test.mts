import globals from 'globals';
import { describe, expect, it } from 'vitest';
import tseslint from 'typescript-eslint';
import { rule } from '../eslint-plugin/rules/test-runtime/environment/no-unused-dom-environment.mts';
import { failureMessagesFor } from '../failure-messages/test-support/harness.mts';
import type { Layout } from '../../adapters/typed/head-policy.mts';
import type { Environments } from './typed/environment-types.mts';
import { resolveLayout } from '../layout.mts';
import {
  testEnvironmentConfigFor,
  testEnvironmentsFromVariables,
} from './test-environment-config.mts';
import { TEST_ENVIRONMENTS_VARIABLE } from './resolve-environment.mts';

const resolveLayoutTyped: (
  config: { sourceRoots: string[]; testRoots: string[] },
  excluded: string[],
) => Layout & { readonly runnableTestGlobs: readonly string[] } = resolveLayout;

const layout = resolveLayoutTyped({ sourceRoots: ['src'], testRoots: ['tests'] }, [
  '**/generated/**',
]);
const logic = "it('adds', () => { expect(1 + 1).toBe(2); });";
const directive = ['@vitest', 'environment'].join('-');
const docblock = (name: string) => `/** ${directive} ${name} */`;
const projectMessage = (environment: string) =>
  rule.meta.messages.unusedProjectEnvironment
    .replaceAll('{{environment}}', environment)
    .replaceAll('{{directive}}', directive);
const unknown = { environment: undefined, scopes: [] };

function messages(projectEnvironments: Environments, filename: string, code = logic): string[] {
  const config = [
    { languageOptions: { parser: tseslint.parser } },
    ...testEnvironmentConfigFor(layout, projectEnvironments),
  ];
  return failureMessagesFor({ config, filename, code });
}

describe('testEnvironmentConfigFor', () => {
  it('emits no block for a project or a scope without test files', () => {
    const withoutTests = { ...layout, runnableTestGlobs: [] };
    const scopes = [
      { files: [], environment: 'jsdom' },
      { files: ['src/ui/**/*.test.ts'], environment: 'jsdom' },
    ];

    const blocks = testEnvironmentConfigFor(withoutTests, { environment: 'jsdom', scopes });

    expect(blocks.map(({ files }) => files)).toEqual([['src/ui/**/*.test.ts']]);
  });

  it('reports pure-logic tests when the project default is a DOM environment', () => {
    const jsdom = { environment: 'jsdom', scopes: [] };
    expect(messages(jsdom, 'src/a.test.ts')).toEqual([projectMessage('jsdom')]);
    expect(messages(jsdom, 'tests/unit/a.spec.ts')).toEqual([projectMessage('jsdom')]);
  });

  it('passes when the project default is node or unknown', () => {
    expect(messages({ environment: 'node', scopes: [] }, 'src/a.test.ts')).toEqual([]);
    expect(messages(unknown, 'src/a.test.ts')).toEqual([]);
  });

  it('reports a directive DOM environment even when the project default is unknown', () => {
    const code = `${docblock('jsdom')}\n${logic}`;
    expect(messages(unknown, 'src/a.test.ts', code)).toEqual([
      rule.meta.messages.unusedDirectiveEnvironment
        .replace('{{environment}}', 'jsdom')
        .replace('{{directive}}', directive),
    ]);
  });

  it('applies project scopes over the default and honours their ignores', () => {
    const environments = {
      environment: 'node',
      scopes: [
        { files: ['src/ui/**/*.test.ts'], ignores: ['src/ui/e2e/**'], environment: 'jsdom' },
      ],
    };
    expect(messages(environments, 'src/ui/a.test.ts')).toEqual([projectMessage('jsdom')]);
    expect(messages(environments, 'src/ui/e2e/a.test.ts')).toEqual([]);
    expect(messages(environments, 'src/core/a.test.ts')).toEqual([]);
  });

  it('lets a DOM project win where several projects match a file', () => {
    const environments = {
      environment: undefined,
      scopes: [
        { files: ['src/**/*.test.ts'], ignores: [], environment: 'node' },
        { files: ['src/ui/**/*.test.ts'], ignores: [], environment: 'jsdom' },
      ],
    };
    expect(messages(environments, 'src/ui/a.test.ts')).toEqual([projectMessage('jsdom')]);
    expect(messages(environments, 'src/core/a.test.ts')).toEqual([]);
  });

  it('applies to runnable test files only, and skips excluded ones', () => {
    const jsdom = { environment: 'jsdom', scopes: [] };
    expect(messages(jsdom, 'tests/helpers.ts')).toEqual([
      'No matching configuration found for tests/helpers.ts.',
    ]);
    expect(messages(jsdom, 'src/generated/a.test.ts')).toEqual([
      'No matching configuration found for src/generated/a.test.ts.',
    ]);
  });
});

describe('testEnvironmentsFromVariables', () => {
  it('reads the environments the parent process resolved', () => {
    const resolved = {
      environment: 'jsdom',
      scopes: [],
      aliases: [{ find: '@', replacement: '/a' }],
    };
    expect(
      testEnvironmentsFromVariables({ [TEST_ENVIRONMENTS_VARIABLE]: JSON.stringify(resolved) }),
    ).toEqual(resolved);
  });

  it('passes bundler aliases into every block and defaults them to none', () => {
    const aliases = [{ find: '@', replacement: '/work/app/src' }];
    const scopes = [{ files: ['src/ui/**/*.test.ts'], ignores: [], environment: 'jsdom' }];
    const blocks = testEnvironmentConfigFor(layout, { environment: 'node', scopes, aliases });
    expect(blocks.map((block) => Object.values(block.rules)[0]?.[1])).toEqual([
      { environment: 'node', aliases, setupFiles: [] },
      { environment: 'jsdom', aliases, setupFiles: [] },
    ]);
    const setupFiles = ['/work/app/setup.ts'];
    const withSetup = testEnvironmentConfigFor(layout, {
      environment: 'jsdom',
      scopes,
      setupFiles,
    });
    expect(withSetup.map((block) => Object.values(block.rules)[0]?.[1].setupFiles)).toEqual([
      setupFiles,
      [],
    ]);
    const resolved = { environment: 'jsdom', scopes: [] };
    expect(
      testEnvironmentsFromVariables({ [TEST_ENVIRONMENTS_VARIABLE]: JSON.stringify(resolved) }),
    ).toEqual({ ...resolved, aliases: [] });
  });

  it('gives the blocks of a DOM environment the browser globals', () => {
    const scopes = [{ files: ['src/ui/**/*.test.ts'], ignores: [], environment: 'happy-dom' }];
    const blocks = testEnvironmentConfigFor(layout, { environment: 'node', scopes });
    expect(blocks.map((block) => block.languageOptions)).toEqual([
      undefined,
      { globals: globals.browser },
    ]);
  });

  it.each([undefined, 'not json', 'null', '{"environment":"jsdom"}'])(
    'treats %s as unknown',
    (value) => {
      expect(testEnvironmentsFromVariables({ [TEST_ENVIRONMENTS_VARIABLE]: value })).toEqual(
        unknown,
      );
    },
  );
});

describe('the runner of the environment rule', () => {
  it('is passed to the rule when one is given, with the setup that registers a DOM', () => {
    const environments = { environment: 'node', scopes: [], globalDom: 'global-jsdom' };
    const blocks = testEnvironmentConfigFor(layout, environments, 'jest');

    expect(blocks.map((block) => Object.values(block.rules)[0]?.[1])).toEqual([
      {
        environment: 'node',
        aliases: [],
        setupFiles: [],
        runner: 'jest',
        globalDom: 'global-jsdom',
      },
    ]);
  });
});
