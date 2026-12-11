import type { Rule } from 'eslint';
import { isRuleModule } from '../../../../shared/values/readers.mts';
import { replayedByEngine } from './replay/engine-replay.mts';
import { conditionsHold } from './engine/engine-requests.mts';
import { ENGINE_PLUGIN_RULES, PLUGIN_RULE_PREFIX } from './engine/engine-rules.mts';
import { ruleLoaders } from './rules.generated.mts';

type Loaders = Readonly<Record<string, () => Promise<{ readonly rule: unknown }>>>;

const loaders: Loaders = ruleLoaders;

export function pluginRule(name: string, rule: unknown): [string, Rule.RuleModule] {
  if (!isRuleModule(rule)) {
    throw new TypeError(`The nitpicker rule ${name} is not an ESLint rule module.`);
  }
  const ruleId = `${PLUGIN_RULE_PREFIX}${name}`;
  return [
    name,
    ENGINE_PLUGIN_RULES.has(name)
      ? replayedByEngine(ruleId, rule, (conditions, filename) =>
          conditionsHold(ruleId, conditions, filename),
        )
      : rule,
  ];
}

export const NITPICKER_RULE_NAMES: readonly string[] = Object.keys(loaders);

/**
 * The rule modules' own `rule` exports for `names`, in that order, importing only their modules. A
 * name that is not a nitpicker rule is an error.
 */
export async function ruleModulesNamed(names: readonly string[]): Promise<Record<string, unknown>> {
  const rules = await Promise.all(
    names.map(async (name) => {
      const load = Object.hasOwn(loaders, name) ? loaders[name] : undefined;
      if (load === undefined) {
        throw new Error(`${name} is not a nitpicker rule`);
      }
      return [name, (await load()).rule] as const;
    }),
  );
  return Object.fromEntries(rules);
}

/** The plugin's rules named `names`, as the plugin holds them, importing only their modules. */
export async function nitpickerRulesNamed(
  names: readonly string[],
): Promise<Record<string, Rule.RuleModule>> {
  const modules = await ruleModulesNamed(names);
  return Object.fromEntries(Object.entries(modules).map(([name, rule]) => pluginRule(name, rule)));
}
