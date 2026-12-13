import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

export const ENGINE_JEST_RULES: ReadonlySet<string> = new Set([
  'jest/expect-expect',
  'jest/no-conditional-expect',
  'jest/no-conditional-in-test',
  'jest/no-identical-title',
  'jest/valid-expect',
]);

type Group = {
  readonly rules: Readonly<Record<string, unknown>>;
  readonly settings?: unknown;
};

type OptionCheck = (value: unknown) => boolean;

const SIMPLE_NAME = /^[\w$*.]+$/u;
const OFF = new Set<unknown>(['off', 0]);

function isNameList(value: unknown): boolean {
  return (
    Array.isArray(value) &&
    value.every((name) => typeof name === 'string' && SIMPLE_NAME.test(name))
  );
}

function isStringList(value: unknown): boolean {
  return Array.isArray(value) && value.every((name) => typeof name === 'string');
}

function isBoolean(value: unknown): boolean {
  return typeof value === 'boolean';
}

function isCount(value: unknown): boolean {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1;
}

function isMinArgs(value: unknown): boolean {
  return typeof value === 'number' && Number.isInteger(value) && value >= 0;
}

const OPTION_CHECKS = new Map<string, Readonly<Record<string, OptionCheck>>>([
  [
    'jest/expect-expect',
    { assertFunctionNames: isNameList, additionalTestBlockFunctions: isStringList },
  ],
  ['jest/no-conditional-in-test', { allowOptionalChaining: isBoolean }],
  [
    'jest/valid-expect',
    { alwaysAwait: isBoolean, asyncMatchers: isStringList, minArgs: isMinArgs, maxArgs: isCount },
  ],
]);

function optionsOf(setting: unknown): readonly unknown[] {
  return Array.isArray(setting) ? setting.slice(1) : [];
}

function severityOf(setting: unknown): unknown {
  return Array.isArray(setting) ? setting[0] : setting;
}

function supportsOptions(ruleId: string, options: readonly unknown[]): boolean {
  const [given, ...rest] = options;
  if (given === undefined) {
    return true;
  }
  const checks = OPTION_CHECKS.get(ruleId);
  if (rest.length > 0 || checks === undefined || typeof given !== 'object' || given === null) {
    return false;
  }
  return Object.entries(given).every(([key, value]) => checks[key]?.(value) === true);
}

function setsJestSettings(group: Group): boolean {
  return fieldOf(group.settings, 'jest') !== undefined;
}

function onEngineIn(group: Group, ruleId: string): boolean {
  const setting = group.rules[ruleId];
  return (
    OFF.has(severityOf(setting)) ||
    (!setsJestSettings(group) && supportsOptions(ruleId, optionsOf(setting)))
  );
}

/** The jest rules every group gives in a form the engine runs: no `jest` settings and options the port reads. */
export function jestRulesOnEngine(groups: readonly Group[]): string[] {
  const given = new Set(
    groups.flatMap((group) => Object.keys(group.rules)).filter((id) => ENGINE_JEST_RULES.has(id)),
  );
  return [...given].filter((ruleId) =>
    groups.every((group) => !Object.hasOwn(group.rules, ruleId) || onEngineIn(group, ruleId)),
  );
}

/** The options of each chosen jest rule a group turns on; a file without the line does not run the rule. */
export function jestSettings(group: Group, chosen: ReadonlySet<string>): string[] {
  return Object.entries(group.rules)
    .filter(
      ([ruleId, setting]) =>
        chosen.has(ruleId) && ENGINE_JEST_RULES.has(ruleId) && !OFF.has(severityOf(setting)),
    )
    .map(([ruleId, setting]) => `${ruleId}.options=${JSON.stringify(listOf(optionsOf(setting)))}`);
}
