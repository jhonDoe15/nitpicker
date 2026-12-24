import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../shared/head-policy.mts';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { domProductionConfigFor } from '../dom-code/dom-code.mts';
import {
  nodeSetupEntries,
  typeScriptFrom,
  globalDomEnvironments,
} from '../global-dom/global-dom.mts';
import { environmentsFromJestConfig } from '../jest/jest-environment.mts';
import {
  LINT_CONFIG,
  TEST_ENVIRONMENT_RULE,
  environmentsOf,
  failureOf,
  loadTestEnvironments,
  testEnvironmentsFor,
} from '../resolve-environment.mts';
import { resolveLayout } from '../../layout.mts';

const tree = scratchTrees('nitpicker-environment-inputs-');

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the checks on what the environment readers hand over', () => {
  it('refuses a result without scopes', () => {
    expect(() => environmentsOf({})).toThrow(
      new TypeError('A test environment reader returned no scopes'),
    );
  });

  it.each([
    [{ failure: 'boom' }, 'boom'],
    [{}, 'unknown failure'],
  ])('reads the failure of %j', (outcome, failure) => {
    expect(failureOf(outcome)).toBe(failure);
  });

  it('refuses a TypeScript module without its API', () => {
    expect(() => typeScriptFrom({})).toThrow(
      new TypeError('The selected TypeScript API does not load'),
    );
  });
});

describe('setup files and options', () => {
  it('runs in node for a setup file that is not a script', () => {
    const root = tree({ 'setup.json': '{}' });

    expect(globalDomEnvironments(root, ['./setup.json'])).toEqual({
      environment: 'node',
      scopes: [],
    });
  });

  it('takes no entry from a setup option at the end of the command', () => {
    expect(nodeSetupEntries({ nodeArguments: ['--import'], arguments_: [] })).toEqual([]);
  });

  it('knows no environment for a Jest config that names none', () => {
    expect(environmentsFromJestConfig({ configs: [{}] }, '/project').environment).toBeUndefined();
  });
});

describe('the production files tests with a DOM reach', () => {
  it('follows only the imports that name a project file, for a scope without ignores', () => {
    const root = tree({
      'src/view.js': "import './missing';\n",
      'test/view.test.js': "import '../src/view';\n",
    });
    const scopes = [{ files: ['test/**'], environment: 'jsdom' }];

    const config = domProductionConfigFor(
      resolveLayout(undefined, undefined, { javascript: true }),
      { environment: 'node', scopes },
      root,
    );

    expect(config[0]?.files).toEqual(['src/view.js']);
  });
});

describe('the environment reader of a runner', () => {
  it('falls back to the Vite reader for a runner it does not know', () => {
    expect(loadTestEnvironments({ projectRoot: tree({}), runner: 'tap' })).toEqual({
      environment: 'node',
      scopes: [],
    });
  });

  it.each([
    [{ configs: [{ testEnvironment: 'jsdom' }] }, 'jsdom', undefined],
    [undefined, undefined, 'package.json'],
  ])('reads what Jest shows: %j', (shown, environment, noticePath) => {
    const root = tree({
      'node_modules/jest/package.json': '{ "name": "jest" }',
      'node_modules/jest/bin/jest.js':
        shown === undefined
          ? 'process.exit(1);\n'
          : `process.stdout.write(JSON.stringify(${JSON.stringify(shown)}, null, 2));\n`,
    });

    const environments = loadTestEnvironments({ projectRoot: root, runner: 'jest' });

    expect([environments.environment, environments.notice?.path]).toEqual([
      environment,
      noticePath,
    ]);
  });

  it('is not asked when the rule is excepted for the whole project', () => {
    const root = tree({ 'test/a.test.ts': '' });
    const exceptions = [{ rule: TEST_ENVIRONMENT_RULE, paths: ['**'] }];
    const policy = path.join(
      tree({ 'policy.json': JSON.stringify({ exceptions }) }),
      'policy.json',
    );
    vi.stubEnv(HEAD_POLICY_ENV, policy);

    expect(
      testEnvironmentsFor({
        projectRoot: root,
        liveProjectRoot: root,
        configRelativePath: LINT_CONFIG,
      }),
    ).toEqual({ environment: undefined, scopes: [] });
  });
});
