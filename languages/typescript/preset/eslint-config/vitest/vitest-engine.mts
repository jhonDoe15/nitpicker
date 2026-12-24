import { isStringList } from '../../../../../shared/config.mts';
import { isBoolean } from '../../../../../shared/rules/facts/shape/checks.mts';
import {
  isNameList,
  isPositiveCount,
  type OptionCheck,
  runnerEngine,
} from '../test-runner-engine/runner-engine.mts';

export const ENGINE_VITEST_RULES: ReadonlySet<string> = new Set([
  'vitest/expect-expect',
  'vitest/no-conditional-expect',
  'vitest/no-conditional-in-test',
  'vitest/no-identical-title',
  'vitest/valid-expect',
  'vitest/no-focused-tests',
]);

const VITEST = runnerEngine({
  rules: ENGINE_VITEST_RULES,
  settingsKey: 'vitest',
  optionChecks: new Map<string, Readonly<Record<string, OptionCheck>>>([
    [
      'vitest/expect-expect',
      { assertFunctionNames: isNameList, additionalTestBlockFunctions: isStringList },
    ],
    ['vitest/no-conditional-expect', { expectAssertions: isBoolean }],
    ['vitest/no-focused-tests', { fixable: isBoolean }],
    [
      'vitest/valid-expect',
      {
        alwaysAwait: isBoolean,
        asyncMatchers: isStringList,
        minArgs: isPositiveCount,
        maxArgs: isPositiveCount,
      },
    ],
  ]),
});

/** The vitest rules every group gives in a form the engine runs. */
export const vitestRulesOnEngine = VITEST.rulesOnEngine;

/** The options of each chosen vitest rule a group turns on, one settings line per rule. */
export const vitestSettings = VITEST.settings;
