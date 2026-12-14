import { isStringList } from '../../../../../shared/config.mts';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';
import type { Group } from '../test-runner-engine/runner-engine.mts';
import { i18nRuleIds } from './i18n-rules.mts';

/** The eslint-plugin-formatjs rules the engine runs, with the preset's wrapper (`formatjs/mod.rs`). */
export const ENGINE_FORMATJS_RULES: ReadonlySet<string> = new Set(i18nRuleIds);

const SETTINGS_KEY = 'formatjs';
const NAME_SETTINGS = ['additionalFunctionNames', 'additionalComponentNames'];
const OFF = new Set<unknown>(['off', 0]);
const MODES = new Set<unknown>(['literal', 'anything']);

type OptionCheck = (options: readonly unknown[]) => boolean;

function hasOnly(value: unknown, key: string, check: (field: unknown) => boolean): boolean {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return false;
  }
  const keys = Object.keys(value);
  return keys.length === 1 && keys[0] === key && check(fieldOf(value, key));
}

function isWholeNumber(value: unknown): boolean {
  return typeof value === 'number' && Number.isInteger(value);
}

/** The options each rule may take on the engine; a rule not named here takes none. */
const OPTION_CHECKS: ReadonlyMap<string, OptionCheck> = new Map([
  ['formatjs/enforce-default-message', ([mode]) => MODES.has(mode)],
  ['formatjs/enforce-description', ([mode]) => MODES.has(mode)],
  ['formatjs/enforce-placeholders', ([given]) => hasOnly(given, 'ignoreList', isStringList)],
  ['formatjs/no-complex-selectors', ([given]) => hasOnly(given, 'limit', isWholeNumber)],
]);

type SettingParts = { readonly severity: unknown; readonly options: readonly unknown[] };

function settingParts(setting: unknown): SettingParts {
  const [severity, ...options] = Array.isArray(setting) ? listOf(setting) : [setting];
  return { severity, options };
}

function supportsOptions(ruleId: string, options: readonly unknown[]): boolean {
  if (options.length === 0) {
    return true;
  }
  return options.length === 1 && OPTION_CHECKS.get(ruleId)?.(options) === true;
}

/**
 * The plugin reads `settings.formatjs`, or the whole `settings` without it. The engine reads the
 * two name lists the preset sets there and nothing else: `ignoreTag` or `excludeMessageDeclCalls`
 * there would change what the rules find.
 */
function supportsSettings(settings: unknown): boolean {
  const given = fieldOf(settings, SETTINGS_KEY);
  if (typeof given !== 'object' || given === null || Array.isArray(given)) {
    return false;
  }
  return Object.entries(given).every(
    ([key, value]) => NAME_SETTINGS.includes(key) && isStringList(value),
  );
}

function onEngineIn(group: Group, ruleId: string): boolean {
  const { severity, options } = settingParts(group.rules[ruleId]);
  return (
    OFF.has(severity) || (supportsSettings(group.settings) && supportsOptions(ruleId, options))
  );
}

/** The formatjs rules every group that sets them gives in a form the engine runs. */
export function formatjsRulesOnEngine(groups: readonly Group[]): string[] {
  const given = new Set(
    groups
      .flatMap((group) => Object.keys(group.rules))
      .filter((ruleId) => ENGINE_FORMATJS_RULES.has(ruleId)),
  );
  return [...given].filter((ruleId) =>
    groups.every((group) => !Object.hasOwn(group.rules, ruleId) || onEngineIn(group, ruleId)),
  );
}

/**
 * The options of each chosen formatjs rule a group turns on, one line per rule, and the group's
 * name lists when it turns any on. A file without a rule's line does not run the rule.
 */
export function formatjsSettings(group: Group, chosen: ReadonlySet<string>): string[] {
  const rules = Object.entries(group.rules)
    .filter(([ruleId]) => chosen.has(ruleId) && ENGINE_FORMATJS_RULES.has(ruleId))
    .map(([ruleId, setting]) => ({ ruleId, ...settingParts(setting) }))
    .filter(({ severity }) => !OFF.has(severity))
    .map(({ ruleId, options }) => `${ruleId}.options=${JSON.stringify(options)}`);
  if (rules.length === 0) {
    return [];
  }
  const given = fieldOf(group.settings, SETTINGS_KEY);
  const names = NAME_SETTINGS.flatMap((key) => {
    const value = fieldOf(given, key);
    return value === undefined ? [] : [`${SETTINGS_KEY}.${key}=${JSON.stringify(value)}`];
  });
  return [...rules, ...names];
}
