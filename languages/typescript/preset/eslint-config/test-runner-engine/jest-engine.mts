import { isCount, isStringList } from '../../../../../shared/config.mts';
import { isBoolean } from '../../../../../shared/rules/facts/checks.mts';
import {
  type Group,
  isNameList,
  isPositiveCount,
  type OptionCheck,
  type RunnerEngine,
  runnerEngine,
} from './runner-engine.mts';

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

/** The eslint-plugin-jest rules the preset also runs in its `node-test` and `mocha` namespaces. */
const STRUCTURE_RULES = [
  'expect-expect',
  'no-commented-out-tests',
  'no-conditional-expect',
  'no-conditional-in-test',
  'no-disabled-tests',
  'no-focused-tests',
  'no-identical-title',
  'no-standalone-expect',
  'valid-describe-callback',
  'valid-expect-in-promise',
  'valid-title',
];

/** The plugin's namespace in the preset, and the key of its shared `settings`. */
const JEST = 'jest';
const NODE_TEST = 'node-test';
const MOCHA = 'mocha';

type OptionChecks = Readonly<Record<string, OptionCheck>>;

const OPTION_CHECKS: readonly (readonly [string, OptionChecks])[] = [
  [
    'expect-expect',
    { assertFunctionNames: isNameList, additionalTestBlockFunctions: isStringList },
  ],
  ['no-conditional-in-test', { allowOptionalChaining: isBoolean }],
  [
    'valid-expect',
    {
      alwaysAwait: isBoolean,
      asyncMatchers: isStringList,
      minArgs: isCount,
      maxArgs: isPositiveCount,
    },
  ],
];

/**
 * The engine side of one namespace of eslint-plugin-jest rules: the jest rules under their own
 * names, the structure rules under `node-test/` and `mocha/` with the `globalPackage` the preset
 * sets there, which the engine's call parser resolves imports against.
 */
function jestNamespace(
  namespace: string,
  ruleNames: readonly string[],
  globalPackage?: string,
): RunnerEngine {
  return {
    rules: new Set(ruleNames.map((name) => `${namespace}/${name}`)),
    settingsKey: JEST,
    settings: globalPackage === undefined ? undefined : { globalPackage },
    optionChecks: new Map(OPTION_CHECKS.map(([name, checks]) => [`${namespace}/${name}`, checks])),
  };
}

const JEST_RULE_NAMES = [...ENGINE_JEST_RULES].map((ruleId) => ruleId.slice(JEST.length + 1));

const NAMESPACES = [
  jestNamespace(JEST, JEST_RULE_NAMES),
  jestNamespace(NODE_TEST, STRUCTURE_RULES, 'node:test'),
  jestNamespace(MOCHA, STRUCTURE_RULES, MOCHA),
].map(runnerEngine);

/** The rules of each eslint-plugin-jest namespace that all groups give as the engine runs them. */
export function jestRulesOnEngine(groups: readonly Group[]): string[] {
  return NAMESPACES.flatMap((namespace) => namespace.rulesOnEngine(groups));
}

/** The options of each chosen eslint-plugin-jest rule a group turns on, one line per rule. */
export function jestSettings(group: Group, chosen: ReadonlySet<string>): string[] {
  return NAMESPACES.flatMap((namespace) => namespace.settings(group, chosen));
}
