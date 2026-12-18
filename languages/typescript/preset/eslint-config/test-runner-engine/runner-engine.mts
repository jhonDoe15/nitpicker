import { isDeepStrictEqual } from 'node:util';
import { fieldOf, listOf } from '../../../../../shared/values/readers.mts';

export type Group = {
  readonly rules: Readonly<Record<string, unknown>>;
  readonly settings?: unknown;
};

/** Whether one option value is one the engine port reads. */
export type OptionCheck = (value: unknown) => boolean;

/**
 * A test-runner ESLint plugin namespace whose rules the engine ports: its rule ids, the key of its
 * shared `settings` with the one value of it the port reads (none when left out), and the option
 * checks of each rule that takes options.
 */
export type RunnerEngine = {
  readonly rules: ReadonlySet<string>;
  readonly settingsKey: string;
  readonly settings?: unknown;
  readonly optionChecks: ReadonlyMap<string, Readonly<Record<string, OptionCheck>>>;
};

const SIMPLE_NAME = /^[\w$*.]+$/u;
const OFF = new Set<unknown>(['off', 0]);

/** Names the port matches as plain words or dotted paths, with `*` as the only pattern. */
export function isNameList(value: unknown): boolean {
  return (
    Array.isArray(value) &&
    value.every((name) => typeof name === 'string' && SIMPLE_NAME.test(name))
  );
}

/** A whole number of at least one. */
export function isPositiveCount(value: unknown): boolean {
  return typeof value === 'number' && Number.isInteger(value) && value >= 1;
}

type SettingParts = {
  readonly severity: unknown;
  readonly options: readonly unknown[];
};

export function settingParts(setting: unknown): SettingParts {
  const [severity, ...options] = Array.isArray(setting) ? listOf(setting) : [setting];
  return { severity, options };
}

function supportsOptions(
  engine: RunnerEngine,
  ruleId: string,
  options: readonly unknown[],
): boolean {
  const [given, ...rest] = options;
  if (given === undefined) {
    return true;
  }
  const checks = engine.optionChecks.get(ruleId);
  if (rest.length > 0 || checks === undefined || typeof given !== 'object' || given === null) {
    return false;
  }
  return Object.entries(given).every(([key, value]) => checks[key]?.(value) === true);
}

function onEngineIn(engine: RunnerEngine, group: Group, ruleId: string): boolean {
  const { severity, options } = settingParts(group.rules[ruleId]);
  return (
    OFF.has(severity) ||
    (isDeepStrictEqual(fieldOf(group.settings, engine.settingsKey), engine.settings) &&
      supportsOptions(engine, ruleId, options))
  );
}

function rulesOnEngine(engine: RunnerEngine, groups: readonly Group[]): string[] {
  const given = new Set(
    groups.flatMap((group) => Object.keys(group.rules)).filter((id) => engine.rules.has(id)),
  );
  return [...given].filter((ruleId) =>
    groups.every(
      (group) => !Object.hasOwn(group.rules, ruleId) || onEngineIn(engine, group, ruleId),
    ),
  );
}

function settingsOf(engine: RunnerEngine, group: Group, chosen: ReadonlySet<string>): string[] {
  return Object.entries(group.rules)
    .filter(([ruleId]) => chosen.has(ruleId) && engine.rules.has(ruleId))
    .map(([ruleId, setting]) => ({ ruleId, ...settingParts(setting) }))
    .filter(({ severity }) => !OFF.has(severity))
    .map(({ ruleId, options }) => `${ruleId}.options=${JSON.stringify(options)}`);
}

/**
 * The engine side of one runner plugin namespace. `rulesOnEngine` gives the rules every group gives
 * in a form the engine runs: the plugin settings the port reads and options it reads. `settings`
 * gives the options of each chosen rule a group turns on; a file without the line does not run the
 * rule.
 */
export function runnerEngine(engine: RunnerEngine): {
  readonly rulesOnEngine: (groups: readonly Group[]) => string[];
  readonly settings: (group: Group, chosen: ReadonlySet<string>) => string[];
} {
  return {
    rulesOnEngine: (groups) => rulesOnEngine(engine, groups),
    settings: (group, chosen) => settingsOf(engine, group, chosen),
  };
}
