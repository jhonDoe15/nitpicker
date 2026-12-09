import type { FactProject, FileFacts } from './typed/rule-facts.mts';
import { ENGINE_PLUGIN_RULES, PLUGIN_RULE_PREFIX } from './engine-rules.mts';

type Asked = readonly (readonly [string, string])[] | undefined;

export const ENGINE_TESTING_LIBRARY_RULES: ReadonlySet<string> = new Set([
  'testing-library/await-async-events',
  'testing-library/await-async-queries',
  'testing-library/await-async-utils',
  'testing-library/no-debugging-utils',
  'testing-library/no-manual-cleanup',
  'testing-library/no-node-access',
  'testing-library/no-test-id-queries',
  'testing-library/no-unnecessary-act',
  'testing-library/prefer-presence-queries',
  'testing-library/prefer-screen-queries',
  'testing-library/prefer-user-event',
  'testing-library/prefer-user-event-setup',
]);

export const ENGINE_REACT_X_RULES: ReadonlySet<string> = new Set([
  'react-x/no-leaked-conditional-rendering',
]);

export function isReactXRuleOnEngine(ruleId: string): boolean {
  return ENGINE_REACT_X_RULES.has(ruleId);
}

export function isTestingLibraryRuleOnEngine(ruleId: string): boolean {
  return ENGINE_TESTING_LIBRARY_RULES.has(ruleId);
}

function pluginRuleName(ruleId: string): string | undefined {
  const name = ruleId.startsWith(PLUGIN_RULE_PREFIX)
    ? ruleId.slice(PLUGIN_RULE_PREFIX.length)
    : undefined;
  return name !== undefined && ENGINE_PLUGIN_RULES.has(name) ? name : undefined;
}

export function engineRuleName(ruleId: string): string {
  return pluginRuleName(ruleId) ?? ruleId;
}

export function isTypedOnEngine(ruleId: string): boolean {
  return (
    isReactXRuleOnEngine(ruleId) ||
    ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.needs === 'types'
  );
}

function optionsOf(setting: unknown): readonly unknown[] {
  return Array.isArray(setting) ? setting.slice(1) : [];
}

function factsOf(ruleId: string): FileFacts | undefined {
  return ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.facts;
}

export function runsOnEngine([ruleId, setting]: readonly [string, unknown]): boolean {
  const options = optionsOf(setting);
  const supports = ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.supports;
  return (
    pluginRuleName(ruleId) !== undefined &&
    (options.length === 0 || factsOf(ruleId) !== undefined) &&
    (supports === undefined || supports(options))
  );
}

type SettingsRequest = {
  readonly rules: Readonly<Record<string, unknown>>;
  readonly filename: string;
  readonly chosen: ReadonlySet<string>;
  readonly project: FactProject;
};

export function engineSettings({ rules, filename, chosen, project }: SettingsRequest): string[] {
  return Object.entries(rules).flatMap(([ruleId, setting]) => {
    const facts = chosen.has(ruleId) ? factsOf(ruleId) : undefined;
    const name = pluginRuleName(ruleId);
    return facts === undefined || name === undefined
      ? []
      : Object.entries(facts(filename, optionsOf(setting), project)).map(
          ([key, value]) => `${name}.${key}=${value}`,
        );
  });
}

export function conditionsHold(ruleId: string, conditions: Asked, filename: string): boolean {
  const answers = ENGINE_PLUGIN_RULES.get(pluginRuleName(ruleId) ?? '')?.conditions ?? {};
  return (conditions ?? []).every(([kind, value]) => {
    const condition = answers[kind];
    if (condition === undefined) {
      throw new Error(
        `The engine asked ${ruleId} about ${kind}, which none of its conditions answers.`,
      );
    }
    return condition(value, filename);
  });
}
