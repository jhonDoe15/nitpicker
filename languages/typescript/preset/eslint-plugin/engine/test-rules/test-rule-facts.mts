import { parseJson, textsOf } from '../../../../../../shared/values/readers.mts';
import { runnerOf, vocabularyOf } from '../../rules/runner-apis/runner-option.mts';
import { readLayout } from '../../../head-policy.mts';
import path from 'node:path';
import { isCollected } from '../../test-isolation/no-uncollected-tests.mts';
import { startsTestCall } from '../../test-isolation/top-level-test-call.mts';
import { loadsProductionModule } from '../../test-isolation/production-source.mts';
import type { RunnerVocabulary } from '../../../test-runner/typed/vocabulary-types.mts';
import { kebab } from '../fact-builders.mts';
import { isOutsideTests } from '../../test-assertions/dropped-callback/declaration-paths.mts';
import type { EngineRule, GroupSettings } from '../typed/rule-facts.mts';
import { domEnvironmentConditions, domEnvironmentSettings } from './dom-environment-facts.mts';

function isProductionModule(filename: string, source: string): boolean {
  if (!source.startsWith('.')) {
    return readLayout().sourceRootOf(source) !== undefined;
  }
  const resolved = path.resolve(path.dirname(filename), source).replaceAll('\\', '/');
  const projectRelative = readLayout().sourcePathOf(resolved);
  return projectRelative !== undefined && !readLayout().isTestFile(projectRelative);
}

export function runnerWords(...words: readonly (keyof RunnerVocabulary)[]): GroupSettings {
  return (options) => {
    const vocabulary = vocabularyOf({ options });
    return Object.fromEntries(words.map((word) => [kebab(word), vocabulary[word]]));
  };
}

function optionJson(options: readonly unknown[], name: string): string {
  return JSON.stringify(Reflect.get(Object(options[0]), name) ?? null);
}

export const TEST_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['bounded-container-teardown', { asks: true }],
  ['container-pause-requires-finally-unpause', { asks: true }],
  ['hermetic-git-in-tests', {}],
  [
    'integration-test-uses-approved-harness',
    {
      settings: (options) => ({
        'approved-functions': optionJson(options, 'approvedFunctions'),
        'approved-subprocesses': optionJson(options, 'approvedSubprocesses'),
      }),
      asks: true,
    },
  ],
  [
    'fake-timers-require-restore',
    {
      settings: (options) => ({
        globals: String(Reflect.get(Object(options[0]), 'globals') === true),
        envs: String(Reflect.get(Object(options[0]), 'envs') === true),
      }),
    },
  ],
  [
    'no-dropped-test-callback',
    { needs: 'types', conditions: { 'declared-in-tests': (value) => !isOutsideTests(value) } },
  ],
  ['no-first-test-charged-setup', { settings: runnerWords('sharedSetupHook') }],
  ['no-fixed-port-in-tests', {}],
  ['no-float-equality-in-tests', {}],
  [
    'no-fixed-sleep-synchronization',
    {
      settings: runnerWords('waitOnCondition', 'advanceFakeTime'),
      asks: true,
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
      settings: runnerWords(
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
        'production-module': loadsProductionModule,
      },
    },
  ],
  [
    'no-real-time-random-or-network',
    {
      settings: (options, project) => ({
        ...runnerWords('fakeClock', 'fixRandom')(options, project),
        network: String(Reflect.get(Object(options[0]), 'network') === true),
      }),
    },
  ],
  ['no-shared-temp-path-in-tests', {}],
  ['no-test-retry', {}],
  [
    'no-uncleared-shared-mock',
    {
      settings: (options) => ({
        'restores-all': String(Reflect.get(Object(options[0]), 'restoresAll') === true),
      }),
    },
  ],
  ['no-undefined-orm-filter', {}],
  [
    'no-uncollected-tests',
    {
      asks: true,
      settings: (options, project) => ({
        ...runnerWords('collectIt')(options, project),
        runner: JSON.stringify([runnerOf({ options }), project.root]),
      }),
      conditions: {
        'not-collected': (value, filename) => {
          const [runner = '', cwd = ''] = textsOf(parseJson(value));
          return !isCollected({ options: [{ runner }], filename, cwd }, startsTestCall);
        },
      },
    },
  ],
  ['no-uninjectable-delay', {}],
  ['no-unpinned-assertion', {}],
  [
    'no-unused-dom-environment',
    { asks: true, settings: domEnvironmentSettings, conditions: domEnvironmentConditions },
  ],
  ['no-wall-clock-bound-in-tests', {}],
  ['no-weak-assertion', {}],
  [
    'no-worker-state-in-concurrent-tests',
    {
      settings: (options) => ({
        concurrent: String(Reflect.get(Object(options[0]), 'concurrent') === true),
      }),
    },
  ],
  ['test-tsconfig-pins-lib-and-types', {}],
  ['no-raised-test-timeout', { asks: true }],
  ['require-test-process-timeout', { asks: true }],
];
