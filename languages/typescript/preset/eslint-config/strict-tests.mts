import type { Linter } from 'eslint';
import tseslint from 'typescript-eslint';
import { nitpickerRules } from '../eslint-plugin/index.mts';
import { codeExtensions, defaultResolvedLayout } from '../layout.mts';
import { promiseChainRule, testControlFlowSelectors } from './strict/strict-control-flow.mts';
import { typeAssertionSelectors } from './strict/strict-escape-hatches.mts';
import type { ScopeLayout } from './typed/config-types.mts';
import { testHonestySelectors } from './test-honesty/selectors.mts';

const processTimeoutRules: Linter.RulesRecord = {
  'nitpicker/require-test-process-timeout': 'error',
};

export const strictTestRules: Linter.RulesRecord = {
  'nitpicker/no-cleanup-skipped-on-failure': 'error',
  'nitpicker/no-git-repository-per-test': 'error',
  'nitpicker/no-shared-temp-path-in-tests': 'error',
  'nitpicker/hermetic-git-in-tests': 'error',
  'nitpicker/no-node-process-per-test': 'error',
  'nitpicker/no-server-or-worker-per-test': 'error',
  'nitpicker/no-raised-test-timeout': 'error',
  'nitpicker/no-test-retry': 'error',
  'nitpicker/no-copied-constant': 'error',
  ...processTimeoutRules,
  'nitpicker/no-first-test-charged-setup': 'error',
  'nitpicker/test-tsconfig-pins-lib-and-types': 'error',
};

function testRestrictedSyntax(): { selector: string; message: string }[] {
  return [...typeAssertionSelectors(), ...testControlFlowSelectors(), ...testHonestySelectors];
}

export const strictTestHelperRules: Linter.RulesRecord = {
  'nitpicker/no-process-globals-outside-main-guard': 'error',
};

export function testAreaGlobsFor(layout: {
  readonly testGlobs: readonly string[];
  readonly sourceTestDirectoryGlobs: readonly string[];
}): string[] {
  return [...layout.testGlobs, ...layout.sourceTestDirectoryGlobs];
}

export function strictTestConfigFor(
  layout: Pick<
    ScopeLayout,
    'testGlobs' | 'sourceTestDirectoryGlobs' | 'excludedGlobs' | 'sourceRoots'
  > & { readonly runnableTestGlobs: readonly string[] } = defaultResolvedLayout,
): Linter.Config[] {
  return [
    {
      files: testAreaGlobsFor(layout),
      ignores: layout.excludedGlobs,
      plugins: { nitpicker: nitpickerRules },
      rules: {
        ...strictTestRules,
        'no-restricted-syntax': ['error', ...testRestrictedSyntax()],
        ...promiseChainRule,
      },
    },
    {
      files: testAreaGlobsFor(layout),
      ignores: [...layout.excludedGlobs, ...layout.runnableTestGlobs],
      plugins: { nitpicker: nitpickerRules },
      rules: strictTestHelperRules,
    },
    {
      files: layout.sourceRoots.map((root) => `${root}/**/test-support/**/*.${codeExtensions}`),
      ignores: layout.excludedGlobs,
      plugins: { nitpicker: nitpickerRules },
      rules: processTimeoutRules,
    },
  ];
}

export function strictTestsConfig(): Linter.Config[] {
  return [
    { languageOptions: { parser: tseslint.parser } },
    ...strictTestConfigFor(defaultResolvedLayout),
  ];
}
