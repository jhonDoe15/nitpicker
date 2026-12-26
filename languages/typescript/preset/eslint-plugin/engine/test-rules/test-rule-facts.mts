import { isInRootFolder } from '../../../layout/source-root/root-paths.mts';
import { readFileSync, statSync } from 'node:fs';
import { vocabularyOf } from '../../rules/runner-apis/runner-option.mts';
import { readLayout } from '../../../head-policy.mts';
import path from 'node:path';
import { isCollected } from '../../test-isolation/no-uncollected-tests.mts';
import { productionModulePath } from '../../test-isolation/production-source.mts';
import type { RunnerVocabulary } from '../../../test-runner/typed/vocabulary-types.mts';
import { kebab } from '../fact-builders.mts';
import { TIMEOUT_ENGINE_RULES } from './timeout-facts.mts';
import { isOutsideTests } from '../../test-assertions/dropped-callback/declaration-paths.mts';
import type { EngineRule, FileFacts } from '../typed/rule-facts.mts';
import { domEnvironmentConditions, domEnvironmentFacts } from './dom-environment-facts.mts';

function isProductionModule(filename: string, source: string): boolean {
  if (!source.startsWith('.')) {
    return readLayout().sourceRootOf(source) !== undefined;
  }
  const resolved = path.resolve(path.dirname(filename), source).replaceAll('\\', '/');
  const projectRelative = readLayout().sourcePathOf(resolved);
  return projectRelative !== undefined && !readLayout().isTestFile(projectRelative);
}

const TOP_LEVEL_TEST_CALL = /^\s*(?:describe|suite|context|it|test|specify|xit|fit|xtest)\b/mu;

function startsTestCall(filename: string): boolean {
  return (
    statSync(filename, { throwIfNoEntry: false })?.isFile() === true &&
    TOP_LEVEL_TEST_CALL.test(readFileSync(filename, 'utf8'))
  );
}

export function runnerWords(...words: readonly (keyof RunnerVocabulary)[]): FileFacts {
  return (_filename, options) => {
    const vocabulary = vocabularyOf({ options });
    return Object.fromEntries(words.map((word) => [kebab(word), vocabulary[word]]));
  };
}

function optionJson(options: readonly unknown[], name: string): string {
  return JSON.stringify(Reflect.get(Object(options[0]), name) ?? null);
}

function isIntegrationTest(filename: string, cwd: string): boolean {
  return isInRootFolder(filename, { roots: readLayout().testRoots, folder: 'integration', cwd });
}

function containerFixtureFact(filename: string): Record<string, string> {
  return { fixture: String(readLayout().isTestFixture(filename, 'container-teardown.ts')) };
}

export const TEST_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['bounded-container-teardown', { facts: containerFixtureFact }],
  ['container-pause-requires-finally-unpause', { facts: containerFixtureFact }],
  ['hermetic-git-in-tests', {}],
  [
    'integration-test-uses-approved-harness',
    {
      facts: (filename, options, { root }) => ({
        integration: String(isIntegrationTest(filename, root)),
        'approved-functions': optionJson(options, 'approvedFunctions'),
        'approved-subprocesses': optionJson(options, 'approvedSubprocesses'),
      }),
    },
  ],
  [
    'fake-timers-require-restore',
    {
      facts: (_filename, options) => ({
        globals: String(Reflect.get(Object(options[0]), 'globals') === true),
        envs: String(Reflect.get(Object(options[0]), 'envs') === true),
      }),
    },
  ],
  [
    'no-dropped-test-callback',
    { needs: 'types', conditions: { 'declared-in-tests': (value) => !isOutsideTests(value) } },
  ],
  ['no-first-test-charged-setup', { facts: runnerWords('sharedSetupHook') }],
  ['no-fixed-port-in-tests', {}],
  ['no-float-equality-in-tests', {}],
  [
    'no-fixed-sleep-synchronization',
    {
      facts: (filename, options, project) => ({
        ...runnerWords('waitOnCondition', 'advanceFakeTime')(filename, options, project),
        fixture: String(readLayout().isTestFixture(filename)),
      }),
    },
  ],
  ['no-listing-order-in-assertions', {}],
  [
    'no-mocking-subject-under-test',
    {
      conditions: {
        'production-subject': (value, filename) =>
          isProductionModule(filename.replaceAll('\\', '/'), value),
        'other-import-is-not-production': (value, filename) =>
          !isProductionModule(filename.replaceAll('\\', '/'), value),
      },
    },
  ],
  [
    'no-partial-output-assertion',
    {
      facts: runnerWords(
        'wholeOutput',
        'fragmentForms',
        'wholeValue',
        'partialForms',
        'variedField',
      ),
    },
  ],
  [
    'no-production-imports-in-setup-files',
    {
      conditions: {
        'production-module': (value, filename) =>
          productionModulePath(value, filename) !== undefined,
      },
    },
  ],
  [
    'no-real-time-random-or-network',
    {
      facts: (filename, options, project) => ({
        ...runnerWords('fakeClock', 'fixRandom')(filename, options, project),
        network: String(Reflect.get(Object(options[0]), 'network') === true),
      }),
    },
  ],
  ['no-shared-temp-path-in-tests', {}],
  ['no-test-retry', {}],
  [
    'no-uncleared-shared-mock',
    {
      facts: (_filename, options) => ({
        'restores-all': String(Reflect.get(Object(options[0]), 'restoresAll') === true),
      }),
    },
  ],
  ['no-undefined-orm-filter', {}],
  [
    'no-uncollected-tests',
    {
      facts: (filename, options, project) => ({
        ...runnerWords('collectIt')(filename, options, project),
        collected: String(
          isCollected({ options, filename, cwd: project.root }, startsTestCall(filename)),
        ),
      }),
    },
  ],
  ['no-uninjectable-delay', {}],
  ['no-unpinned-assertion', {}],
  [
    'no-unused-dom-environment',
    { facts: domEnvironmentFacts, conditions: domEnvironmentConditions },
  ],
  ['no-wall-clock-bound-in-tests', {}],
  ['no-weak-assertion', {}],
  [
    'no-worker-state-in-concurrent-tests',
    {
      facts: (_filename, options) => ({
        concurrent: String(Reflect.get(Object(options[0]), 'concurrent') === true),
      }),
    },
  ],
  ['test-tsconfig-pins-lib-and-types', {}],
  ...TIMEOUT_ENGINE_RULES,
];
