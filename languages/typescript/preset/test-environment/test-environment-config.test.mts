import globals from 'globals';
import { describe, expect, it } from 'vitest';
import { ruleMessages } from '../eslint-plugin/test-support/engine-cases/asked/asked-rule.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import { failureMessagesFor } from '../failure-messages/test-support/harness.mts';
import type { Environments } from './typed/environment-types.mts';
import { policyPart } from '../test-support/policy-part.mts';
import { testEnvironmentsFromVariables } from './test-environment-config.mts';
import { TEST_ENVIRONMENTS_VARIABLE, TEST_ENVIRONMENT_RULE } from './resolve-environment.mts';

const logic = "it('adds', () => { expect(1 + 1).toBe(2); });";
const directive = ['@vitest', 'environment'].join('-');
const docblock = (name: string) => `/** ${directive} ${name} */`;
const ruleText = (id: string) => ruleMessages('no-unused-dom-environment')[id] ?? '';
const projectMessage = (environment: string) =>
  ruleText('unusedProjectEnvironment')
    .replaceAll('{{environment}}', environment)
    .replaceAll('{{directive}}', directive);
const unknown = { environment: undefined, scopes: [] };

async function environmentPolicy(environments: Environments, tests: object = {}) {
  const [parser = {}, ...entries] = await policyPart(['test-honesty'], {
    policy: { exclude: ['**/generated/**'], tools: { tests } },
    variables: { [TEST_ENVIRONMENTS_VARIABLE]: JSON.stringify(environments) },
  });
  const blocks = entries.filter(({ rules }) => rules?.[TEST_ENVIRONMENT_RULE] !== undefined);
  return { config: [parser, ...blocks], blocks };
}

async function optionsFor(environments: Environments, tests?: object): Promise<unknown[]> {
  const { blocks } = await environmentPolicy(environments, tests);
  return blocks.map(({ rules }) => listOf(rules?.[TEST_ENVIRONMENT_RULE])[1]);
}

async function messages(
  environments: Environments,
  filename: string,
  code = logic,
): Promise<string[]> {
  const { config } = await environmentPolicy(environments);
  return failureMessagesFor({ config, filename, code });
}

describe('the lint policy about test environments', () => {
  it('emits no block for a project or a scope without test files', async () => {
    const testFiles = {
      include: [],
      exclude: [],
      includeRegexes: ['^checks/'],
      excludeRegexes: [],
    };
    const withoutTests = { runner: 'jest', testFiles };
    const scopes = [
      { files: [], environment: 'jsdom' },
      { files: ['src/ui/**/*.test.ts'], environment: 'jsdom' },
    ];

    const { blocks } = await environmentPolicy({ environment: 'jsdom', scopes }, withoutTests);

    expect(blocks.map(({ files }) => files)).toEqual([['src/ui/**/*.test.ts']]);
  });

  it('reports pure-logic tests when the project default is a DOM environment', async () => {
    const jsdom = { environment: 'jsdom', scopes: [] };
    expect(await messages(jsdom, 'src/a.test.ts')).toEqual([projectMessage('jsdom')]);
    expect(await messages(jsdom, 'tests/unit/a.spec.ts')).toEqual([projectMessage('jsdom')]);
  });

  it('passes when the project default is node or unknown', async () => {
    expect(await messages({ environment: 'node', scopes: [] }, 'src/a.test.ts')).toEqual([]);
    expect(await messages(unknown, 'src/a.test.ts')).toEqual([]);
  });

  it('reports a directive DOM environment even when the project default is unknown', async () => {
    const code = `${docblock('jsdom')}\n${logic}`;
    expect(await messages(unknown, 'src/a.test.ts', code)).toEqual([
      ruleText('unusedDirectiveEnvironment')
        .replace('{{environment}}', 'jsdom')
        .replace('{{directive}}', directive),
    ]);
  });

  it('applies project scopes over the default and honours their ignores', async () => {
    const environments = {
      environment: 'node',
      scopes: [
        { files: ['src/ui/**/*.test.ts'], ignores: ['src/ui/e2e/**'], environment: 'jsdom' },
      ],
    };
    expect(await messages(environments, 'src/ui/a.test.ts')).toEqual([projectMessage('jsdom')]);
    expect(await messages(environments, 'src/ui/e2e/a.test.ts')).toEqual([]);
    expect(await messages(environments, 'src/core/a.test.ts')).toEqual([]);
  });

  it('lets a DOM project win where several projects match a file', async () => {
    const environments = {
      environment: undefined,
      scopes: [
        { files: ['src/**/*.test.ts'], ignores: [], environment: 'node' },
        { files: ['src/ui/**/*.test.ts'], ignores: [], environment: 'jsdom' },
      ],
    };
    expect(await messages(environments, 'src/ui/a.test.ts')).toEqual([projectMessage('jsdom')]);
    expect(await messages(environments, 'src/core/a.test.ts')).toEqual([]);
  });

  it('applies to runnable test files only, and skips excluded ones', async () => {
    const jsdom = { environment: 'jsdom', scopes: [] };
    expect(await messages(jsdom, 'tests/helpers.ts')).toEqual([
      'No matching configuration found for tests/helpers.ts.',
    ]);
    expect(await messages(jsdom, 'src/generated/a.test.ts')).toEqual([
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

  it('passes bundler aliases into every block and defaults them to none', async () => {
    const aliases = [{ find: '@', replacement: '/work/app/src' }];
    const scopes = [{ files: ['src/ui/**/*.test.ts'], ignores: [], environment: 'jsdom' }];
    const runner = 'vitest';
    expect(await optionsFor({ environment: 'node', scopes, aliases })).toEqual([
      { environment: 'node', aliases, setupFiles: [], runner },
      { environment: 'jsdom', aliases, setupFiles: [], runner },
    ]);
    const setupFiles = ['/work/app/setup.ts'];
    const withSetup = await optionsFor({ environment: 'jsdom', scopes, setupFiles });
    expect(withSetup.map((options) => fieldOf(options, 'setupFiles'))).toEqual([setupFiles, []]);
    const resolved = { environment: 'jsdom', scopes: [] };
    expect(
      testEnvironmentsFromVariables({ [TEST_ENVIRONMENTS_VARIABLE]: JSON.stringify(resolved) }),
    ).toEqual({ ...resolved, aliases: [] });
  });

  it('gives the blocks of a DOM environment the browser globals', async () => {
    const scopes = [{ files: ['src/ui/**/*.test.ts'], ignores: [], environment: 'happy-dom' }];
    const { blocks } = await environmentPolicy({ environment: 'node', scopes });
    expect(blocks.map((block) => block.languageOptions?.['globals'])).toEqual([
      {},
      globals.browser,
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
  it('is passed to the rule, with the setup that registers a DOM', async () => {
    const environments = { environment: 'node', scopes: [], globalDom: 'global-jsdom' };
    const tests = { runner: 'jest' };

    expect(await optionsFor(environments, tests)).toEqual([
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
