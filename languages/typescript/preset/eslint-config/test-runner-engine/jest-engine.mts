import { isCount, isStringList } from '../../../../../shared/config.mts';
import { isBoolean } from '../../../../../shared/rules/facts/checks.mts';
import { isNameList, isPositiveCount, type OptionCheck, runnerEngine } from './runner-engine.mts';

export const ENGINE_JEST_RULES: ReadonlySet<string> = new Set([
  'jest/expect-expect',
  'jest/no-conditional-expect',
  'jest/no-conditional-in-test',
  'jest/no-identical-title',
  'jest/valid-expect',
  'jest/no-focused-tests',
  'jest/no-disabled-tests',
  'jest/no-commented-out-tests',
  'jest/no-mocks-import',
  'jest/valid-title',
  'jest/valid-describe-callback',
  'jest/no-standalone-expect',
  'jest/valid-expect-in-promise',
]);

const JEST = runnerEngine({
  rules: ENGINE_JEST_RULES,
  settingsKey: 'jest',
  optionChecks: new Map<string, Readonly<Record<string, OptionCheck>>>([
    [
      'jest/expect-expect',
      { assertFunctionNames: isNameList, additionalTestBlockFunctions: isStringList },
    ],
    ['jest/no-conditional-in-test', { allowOptionalChaining: isBoolean }],
    [
      'jest/valid-expect',
      {
        alwaysAwait: isBoolean,
        asyncMatchers: isStringList,
        minArgs: isCount,
        maxArgs: isPositiveCount,
      },
    ],
  ]),
});

/** The jest rules every group gives in a form the engine runs. */
export const jestRulesOnEngine = JEST.rulesOnEngine;

/** The options of each chosen jest rule a group turns on, one settings line per rule. */
export const jestSettings = JEST.settings;
