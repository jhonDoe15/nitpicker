import path from 'node:path';
import type { ESLint, Linter } from 'eslint';
import { codeExtensions } from '../../layout.mts';
import { escapeHatchLinterOptions } from '../strict/strict-escape-hatches.mts';
import { type ScopeLayout, linterConfigs } from '../typed/config-types.mts';
import { testAreaGlobsFor } from '../strict-tests.mts';
import { restrictedMatchers } from './restricted-matchers.mts';
import { browserTestPlugins, browserTestRuleIds } from './browser-tests/browser-test-rules.mts';
import type { MockClearingScope } from './mock-clearing/mock-clearing.mts';
import { policyPlugin } from '../registry/policy-plugins.mts';
import { nitpickerRules } from '../../eslint-plugin/index.mts';

const vitest = policyPlugin('@vitest/eslint-plugin');
const jest = policyPlugin('eslint-plugin-jest');

type TestLayout = ScopeLayout & {
  readonly unitTestGlobs: string[];
  readonly colocatedTests: boolean;
  readonly runnerSourceTestGlobs?: readonly string[];
};
type Restores = {
  readonly scope: string;
  readonly globals: boolean;
  readonly envs: boolean;
  readonly concurrent: boolean;
};
type StubOptions = {
  readonly runner?: string;
  readonly setupFiles?: string[];
  readonly setupFilesBesideTests?: string[];
  readonly stubRestores?: readonly Restores[];
  readonly mockClearingScopes?: readonly MockClearingScope[];
  readonly testRootsOnDisk?: string[];
  readonly assertionFunctionNames?: string[];
};

type MockClearingBlock = {
  readonly clearing: MockClearingScope['clearing'];
  readonly entry: Linter.RuleEntry;
  readonly areas: readonly string[];
};

const ERROR = 'error';

const MATCHER_PLUGINS: Readonly<Record<string, Readonly<Record<string, ESLint.Plugin>>>> = {
  vitest: { vitest },
  jest: { jest },
};

function matcherRules(runner: string): Linter.RulesRecord {
  if (MATCHER_PLUGINS[runner] === undefined) {
    return {};
  }
  return {
    [`${runner}/no-restricted-matchers`]: [ERROR, restrictedMatchers],
    [`${runner}/prefer-called-with`]: ERROR,
    [`${runner}/require-to-throw-message`]: ERROR,
  };
}

function unitTestGlobsFor(layout: TestLayout): string[] {
  return [
    ...layout.unitTestGlobs,
    ...layout.testGlobs.filter((glob) => glob.includes('.{test,spec}.')),
    ...(layout.runnerSourceTestGlobs ?? []),
  ];
}

function runnableTestGlobs(roots: readonly string[]): string[] {
  return roots.map((root) => path.posix.join(root, `**/*.{test,spec}.${codeExtensions}`));
}

function stubRestoreBlock(
  restores: Restores,
  { projectGlobs, ignores }: { projectGlobs: string[]; ignores: string[] },
) {
  return {
    files: restores.scope === '.' ? projectGlobs : runnableTestGlobs([restores.scope]),
    ignores,
    plugins: { nitpicker: nitpickerRules },
    rules: {
      'nitpicker/fake-timers-require-restore': [
        ERROR,
        { globals: !restores.globals, envs: !restores.envs },
      ],
      'nitpicker/no-worker-state-in-concurrent-tests': [ERROR, { concurrent: restores.concurrent }],
    },
  };
}

function stubRestoreConfigFor(
  layout: TestLayout,
  { setupFiles, stubRestores }: { setupFiles: string[]; stubRestores: readonly Restores[] },
) {
  const context = {
    ignores: [...layout.excludedGlobs, ...setupFiles],
    projectGlobs: runnableTestGlobs([...layout.testRoots, ...layout.sourceRoots]),
  };
  return [{ scope: '.', globals: false, envs: false, concurrent: false }, ...stubRestores].map(
    (restores) => stubRestoreBlock(restores, context),
  );
}

function testPlacementBlock(
  layout: TestLayout,
  { testAreaGlobs, testRootsOnDisk }: { testAreaGlobs: string[]; testRootsOnDisk: string[] },
) {
  const options = layout.colocatedTests
    ? { colocated: true }
    : { testRoot: testRootsOnDisk[0] ?? layout.testRoots[0] };
  return {
    files: layout.sourceGlobs,
    ignores: [...layout.excludedGlobs, ...testAreaGlobs],
    plugins: { nitpicker: nitpickerRules },
    rules: { 'nitpicker/no-test-helpers-in-source': [ERROR, options] },
  };
}

function honestyRulesBlock(
  layout: TestLayout,
  {
    files,
    runner,
    assertionFunctionNames,
  }: { files: string[]; runner: string; assertionFunctionNames: string[] },
) {
  const runnerOption = { runner };
  return {
    files,
    ignores: layout.excludedGlobs,
    linterOptions: escapeHatchLinterOptions,
    plugins: { nitpicker: nitpickerRules, ...browserTestPlugins, ...MATCHER_PLUGINS[runner] },
    rules: {
      ...Object.fromEntries(browserTestRuleIds.map((id) => [id, ERROR])),
      'nitpicker/no-comments': [ERROR, { suppressionsOnly: true }],
      'nitpicker/no-shared-test-state': ERROR,
      'nitpicker/no-uncleared-shared-mock': ERROR,
      'nitpicker/no-undefined-orm-filter': ERROR,
      'nitpicker/no-copy-pasted-tests': [ERROR, runnerOption],
      'nitpicker/fake-timers-require-restore': ERROR,
      'nitpicker/no-real-time-random-or-network': [ERROR, runnerOption],
      'nitpicker/no-switched-off-tests': ERROR,
      'nitpicker/no-unpinned-assertion': ERROR,
      'nitpicker/no-float-equality-in-tests': ERROR,
      'nitpicker/no-assertion-in-loop': [ERROR, { assertionFunctionNames }],
      'nitpicker/no-unowned-async-assertion': ERROR,
      'nitpicker/no-weak-assertion': ERROR,
      'nitpicker/no-fixed-port-in-tests': ERROR,
      'nitpicker/no-unhandled-request-passthrough': ERROR,
      'nitpicker/no-moving-image-in-tests': ERROR,
      'nitpicker/no-inherited-git-environment': ERROR,
      'nitpicker/no-listing-order-in-assertions': ERROR,
      'nitpicker/no-wall-clock-bound-in-tests': ERROR,
      ...matcherRules(runner),
    },
  };
}

function mockClearingBlock(
  scopes: readonly MockClearingScope[],
  { clearing, entry, areas }: MockClearingBlock,
) {
  const folders = scopes
    .filter((each) => each.clearing === clearing)
    .map(({ scope }) => path.posix.join(scope === '.' ? '' : scope, `**/*.${codeExtensions}`));
  const files = areas.flatMap((area) => folders.map((folder) => [area, folder]));
  return files.length === 0
    ? []
    : [
        {
          files,
          plugins: { nitpicker: nitpickerRules },
          rules: { 'nitpicker/no-uncleared-shared-mock': entry },
        },
      ];
}

function mockClearingBlocks(
  layout: TestLayout,
  { scopes, areas }: { scopes: readonly MockClearingScope[]; areas: readonly string[] },
) {
  return [
    ...mockClearingBlock(scopes, {
      clearing: 'restores',
      entry: [ERROR, { restoresAll: true }],
      areas,
    }).map((block) => ({ ...block, ignores: layout.excludedGlobs })),
    ...mockClearingBlock(scopes, { clearing: 'clears', entry: 'off', areas }),
  ];
}

function setupFileBlocks(setupFiles: string[], setupFilesBesideTests: string[]) {
  const beside = {
    files: setupFilesBesideTests,
    plugins: { nitpicker: nitpickerRules },
    rules: { 'nitpicker/no-production-imports-in-setup-files': ERROR },
  };
  const all = {
    files: setupFiles,
    plugins: { nitpicker: nitpickerRules },
    rules: {
      'nitpicker/no-unhandled-request-passthrough': ERROR,
      'nitpicker/no-moving-image-in-tests': ERROR,
      'nitpicker/no-inherited-git-environment': ERROR,
    },
  };
  return [beside, all].filter(({ files }) => files.length > 0);
}

export function testHonestyConfigFor(
  layout: TestLayout,
  {
    runner = 'vitest',
    setupFiles = [],
    setupFilesBesideTests = setupFiles,
    stubRestores = [],
    mockClearingScopes = [],
    testRootsOnDisk = layout.testRoots,
    assertionFunctionNames = [],
  }: StubOptions = {},
): Linter.Config[] {
  const files = testAreaGlobsFor(layout);
  const runnerOption = { runner };
  return linterConfigs([
    honestyRulesBlock(layout, { files, runner, assertionFunctionNames }),
    {
      files: unitTestGlobsFor(layout),
      ignores: layout.excludedGlobs,
      plugins: { nitpicker: nitpickerRules },
      rules: {
        'nitpicker/no-real-time-random-or-network': [ERROR, { network: true, ...runnerOption }],
      },
    },
    testPlacementBlock(layout, { testAreaGlobs: files, testRootsOnDisk }),
    ...stubRestoreConfigFor(layout, { setupFiles, stubRestores }),
    {
      files,
      ignores: layout.excludedGlobs,
      plugins: { nitpicker: nitpickerRules },
      rules: { 'nitpicker/no-uncollected-tests': [ERROR, runnerOption] },
    },
    ...setupFileBlocks(setupFiles, setupFilesBesideTests),
    ...mockClearingBlocks(layout, { scopes: mockClearingScopes, areas: files }),
  ]);
}
