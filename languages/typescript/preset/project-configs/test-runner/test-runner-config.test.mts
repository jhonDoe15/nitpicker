import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { afterEach, describe, expect, it } from 'vitest';
import { validateConfig } from '../../../../../core/configuration/validate.mts';
import { withHeadCheckoutFacts } from '../../head-policy.mts';
import { retryValues, vitestRetryArguments } from './test-retry.mts';
import { runArea } from '../../../adapters/test-runners/test-support/runner-project.mts';
import { projectTestRetry } from './test-runner-config.mts';
import { linkSentence } from '../../../../../shared/messages/test-support/link-sentence.mts';
import { OPT_IN, TESTS_FAILED, createRetryProjects } from './test-support/retry-projects.mts';

const projects = createRetryProjects();

afterEach(() => {
  projects.remove();
});

const ORDERINGS = [['nitpicker'], ['project'], ['project', 'nitpicker'], ['nitpicker', 'project']];
const EACH_ORDERING = ORDERINGS.map((precedence) => [precedence]);
const VITEST_FORM =
  'a whole number from 0 to 10 or { count, delay, condition } with a count from 0 to 10, ' +
  'a delay from 0 to 10000 ms and a condition that is a RegExp without flags';
const expectedFailures = (precedence: string[]) =>
  precedence[0] === 'project' ? [] : TESTS_FAILED;
const vitestRetry = (retry: number | string) => ({
  'vitest.config.mjs': `export default { test: { retry: ${String(retry)} } };\n`,
});

describe('the test runner retries a project opts into', () => {
  it.each(EACH_ORDERING)(
    'retries a Vitest test as test.retry says only when %j puts the project first',
    async (precedence) => {
      const root = projects.vitestProject(vitestRetry(1));

      expect(await projects.coverageWith(root, precedence)).toEqual(expectedFailures(precedence));
    },
  );

  it.each(EACH_ORDERING)(
    'retries a Mocha test as .mocharc retries says only when %j puts the project first',
    async (precedence) => {
      const root = projects.mochaProject({ '.mocharc.json': '{ "retries": 1 }' });

      expect(await projects.coverageWith(root, precedence)).toEqual(expectedFailures(precedence));
    },
  );

  it.each([
    [
      'the mocha key of package.json',
      { 'package.json': { name: 'p', mocha: { retries: 1, spec: 'test/**/*.test.ts' } } },
    ],
    ['a .mocharc.mjs', { '.mocharc.mjs': 'export default { retries: 1 };\n' }],
    [
      'the config the test script names',
      {
        'package.json': {
          name: 'p',
          scripts: { test: "mocha --config config/mocha.json 'test/**/*.test.ts'" },
        },
        'config/mocha.json': '{ "retries": 1 }',
        '.mocharc.json': '{ "retries": 0 }',
      },
    ],
  ])('retries a Mocha test as %s says', async (_name, files) => {
    const root = projects.mochaProject(files);

    expect(await projects.coverageWith(root, ['project'])).toEqual([]);
    expect(await projects.coverageWith(root, ['nitpicker'])).toEqual(TESTS_FAILED);
  });

  it('applies the root test.retry of Vitest to every project', async () => {
    const config = (retry: string, projectRetry: string) =>
      `export default { test: { ${retry}projects: [{ test: { name: 'unit', include: ['test/**/*.test.ts'], ${projectRetry} } }] } };\n`;

    expect(
      await projects.coverageWith(
        projects.vitestProject({ 'vitest.config.mjs': config('retry: 1, ', '') }),
        ['project'],
      ),
    ).toEqual([]);
    expect(
      await projects.coverageWith(
        projects.vitestProject({ 'vitest.config.mjs': config('', 'retry: 1') }),
        ['project'],
      ),
    ).toEqual(TESTS_FAILED);
  });

  it('keeps Mocha from bailing or forbidding .only through its rc file', async () => {
    const root = projects.mochaProject({
      '.mocharc.json': '{ "retries": 1, "bail": true, "forbid-only": true }',
      'test/pick.test.ts': [
        "import assert from 'node:assert/strict';",
        "describe('pick', () => {",
        "  it.only('is the only test', () => assert.equal(1, 1));",
        "  it('is skipped', () => assert.equal(1, 2));",
        '});',
        '',
      ].join('\n'),
    });

    expect(await projects.coverageWith(root, ['project'])).toEqual([]);
  });

  it('reports every failing Mocha test although the rc file bails', async () => {
    const failing = (name: string) => `  it('${name}', () => assert.equal(1, 2));`;
    const root = projects.mochaProject({
      '.mocharc.json': '{ "bail": true }',
      'test/pick.test.ts': [
        "import assert from 'node:assert/strict';",
        "describe('pick', () => {",
        failing('first'),
        failing('second'),
        '});',
        '',
      ].join('\n'),
    });

    const [finding] = await runArea('coverage', root);

    expect(finding?.message).toBe(
      '2 tests fail; coverage, CRAP and mutation were skipped. Fix the tests and rerun:\n' +
        '  test/pick.test.ts:3 > pick first: AssertionError [ERR_ASSERTION]: Expected values to be strictly equal:\n' +
        '    expected: 2\n' +
        '    received: 1\n' +
        '  test/pick.test.ts:4 > pick second: AssertionError [ERR_ASSERTION]: Expected values to be strictly equal:\n' +
        '    expected: 2\n' +
        '    received: 1',
    );
  });
});

describe('the retry values and Vitest arguments of a retry setting', () => {
  it('turns each part of a retry object into its own argument', () => {
    expect(vitestRetryArguments({})).toEqual([]);
    expect(vitestRetryArguments({ count: 2 })).toEqual(['--retry.count=2']);
    expect(vitestRetryArguments({ delay: 5 })).toEqual(['--retry.delay=5']);
    expect(vitestRetryArguments({ condition: { source: 'flaky', flags: '' } })).toEqual([
      '--retry.condition=flaky',
    ]);
  });

  it('reports the count, delay and condition of a retry setting', () => {
    expect(retryValues(undefined)).toEqual({ retry: 0, 'retry.delay': 0 });
    expect(retryValues(3)).toEqual({ retry: 3, 'retry.delay': 0 });
    expect(retryValues({ count: 2, delay: 5, condition: { source: 'flaky', flags: '' } })).toEqual({
      retry: 2,
      'retry.delay': 5,
      'retry.condition': '/flaky/',
    });
    expect(retryValues({ delay: 7 })).toEqual({ retry: 0, 'retry.delay': 7 });
  });
});

describe('the retry captured from the head checkout', () => {
  it('reads test.retry with its count, delay and condition', () => {
    const root = projects.vitestProject({
      'vitest.config.ts':
        'const retry: object = { count: 2, delay: 5, condition: /flaky/ };\nexport default { test: { retry } };\n',
    });

    const tests = projects.headTests(root, OPT_IN);
    expect(fieldOf(tests, 'projectConfig')).toEqual({
      runner: 'vitest',
      retry: { count: 2, delay: 5, condition: { source: 'flaky', flags: '' } },
    });
    expect(projectTestRetry('vitest', tests)).toEqual(
      fieldOf(fieldOf(tests, 'projectConfig'), 'retry'),
    );
    expect(vitestRetryArguments(projectTestRetry('vitest', tests))).toEqual([
      '--retry.count=2',
      '--retry.delay=5',
      '--retry.condition=flaky',
    ]);
    expect(vitestRetryArguments(1)).toEqual(['--retry=1']);
    expect(vitestRetryArguments(undefined)).toEqual([]);
    expect(projectTestRetry('mocha', tests)).toBe(undefined);
  });

  it('copies the head checkout values onto the base policy', () => {
    const head = projects.headTests(
      projects.mochaProject({ '.mocharc.yml': 'retries: 3\n' }),
      OPT_IN,
    );
    const base = withHeadCheckoutFacts(
      { tools: { tests: { precedence: OPT_IN, projectConfig: { runner: 'mocha', retry: 0 } } } },
      { tools: { tests: head } },
    );

    expect(base.tools?.tests?.['projectConfig']).toEqual({ runner: 'mocha', retry: 3 });
  });

  it('never reads the config without the opt-in or while nitpicker wins', () => {
    const root = projects.vitestProject({ 'vitest.config.mjs': 'throw new Error("read");\n' });

    expect(projects.headTests(root, ['nitpicker'])).toEqual({
      precedence: ['nitpicker'],
      detectedRunner: 'vitest',
    });
    expect(projects.headTests(root, ['nitpicker', 'project'])).toEqual({
      precedence: ['nitpicker', 'project'],
      detectedRunner: 'vitest',
    });
    expect(projectTestRetry('vitest', { precedence: ['nitpicker'] })).toBe(undefined);
    expect(
      projectTestRetry('vitest', {
        precedence: ['nitpicker', 'project'],
        projectConfigError: 'unused',
      }),
    ).toBe(undefined);
  });

  it.each([
    [
      'no Vitest config',
      () => projects.vitestProject({}),
      `"tools.tests.precedence" lists "project" but a vitest.config.* or vite.config.* is missing: create it, or remove "project" from tools.tests.precedence. ${linkSentence('projectToolConfigMissing')}`,
    ],
    [
      'a Vitest config that throws',
      () => projects.vitestProject({ 'vitest.config.mjs': 'throw new Error("broken config");\n' }),
      'vitest.config.mjs could not be loaded: broken config',
    ],
    [
      'a test.retry that is not a count',
      () => projects.vitestProject(vitestRetry(-1)),
      `test.retry in vitest.config.mjs is -1: it must be ${VITEST_FORM}`,
    ],
    [
      'a test.retry count above the cap',
      () => projects.vitestProject(vitestRetry(11)),
      `test.retry in vitest.config.mjs is 11: it must be ${VITEST_FORM}`,
    ],
    [
      'a test.retry delay above the cap',
      () => projects.vitestProject(vitestRetry('{ count: 1, delay: 10001 }')),
      `test.retry in vitest.config.mjs is {"count":1,"delay":10001}: it must be ${VITEST_FORM}`,
    ],
    [
      'a test.retry condition with flags',
      () => projects.vitestProject(vitestRetry('{ count: 1, condition: /x/i }')),
      `test.retry in vitest.config.mjs is {"count":1,"condition":{"source":"x","flags":"i"}}: it must be ${VITEST_FORM}`,
    ],
    [
      'a test.retry condition that is a function',
      () => projects.vitestProject(vitestRetry('{ count: 1, condition: () => true }')),
      `test.retry in vitest.config.mjs is {"count":1,"condition":{"type":"function"}}: it must be ${VITEST_FORM}`,
    ],
    [
      'no Mocha config',
      () => projects.mochaProject({}),
      `"tools.tests.precedence" lists "project" but a .mocharc.* file or a "mocha" key in package.json is missing: create it, or remove "project" from tools.tests.precedence. ${linkSentence('projectToolConfigMissing')}`,
    ],
    [
      'Mocha retries that are not a count',
      () => projects.mochaProject({ '.mocharc.json': '{ "retries": "often" }' }),
      "Mocha's retries is not a number: it must be a whole number from 0 to 10",
    ],
    [
      'Mocha retries above the cap',
      () => projects.mochaProject({ '.mocharc.json': '{ "retries": 11 }' }),
      "Mocha's retries is 11: it must be a whole number from 0 to 10",
    ],
  ])('makes %s a tool error of the test run', (_name, create, message) => {
    const tests = projects.headTests(create(), OPT_IN);

    expect(fieldOf(tests, 'projectConfig')).toBe(undefined);
    expect(fieldOf(tests, 'projectConfigError')).toBe(message);
    expect(() => projectTestRetry('vitest', tests)).toThrow(
      textOf(fieldOf(tests, 'projectConfigError')),
    );
  });

  it.each([
    ['jest', 'Jest'],
    ['node', 'node:test'],
  ])('rejects the opt-in for %s, whose config nitpicker reads as it is', (runner, name) => {
    const tests = projects.headTests(projects.vitestProject({}), OPT_IN, runner);

    expect(fieldOf(tests, 'projectConfigError')).toBe(
      `"tools.tests.precedence" lists "project", but ${name} has no config option it changes: remove "project" from tools.tests.precedence`,
    );
  });

  it.each(EACH_ORDERING)('accepts the ordering %j next to the runner', (precedence) => {
    const config = { tools: { tests: { runner: 'mocha', precedence } } };

    expect(validateConfig(config)).toEqual(config);
  });

  it('rejects a malformed ordering next to the runner', () => {
    expect(() => validateConfig({ tools: { tests: { precedence: ['vitest'] } } })).toThrow(
      '"tools.tests.precedence" must list "project", "nitpicker" or both, each once, highest first',
    );
  });
});
