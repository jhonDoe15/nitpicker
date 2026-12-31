import type { Linter } from 'eslint';
import { fieldOf } from '../../../../../../shared/values/readers.mts';

type Plugins = NonNullable<Linter.Config['plugins']>;

const CORE = '@';

export type Definition = {
  readonly name: string;
  readonly copy: number;
  readonly rule: unknown;
  readonly plugins: Plugins;
};

export type PluginCopies = {
  /** Every definition of a rule, by the name the config data gives it, with the plugins to ask it with. */
  readonly definitions: (ruleId: string) => readonly Definition[];
  /** Which plugin an entry means by each name that stands for several plugins. */
  readonly meant: (entry: Linter.Config) => Readonly<Record<string, number>>;
};

function splitRuleId(ruleId: string): readonly [plugin: string, name: string] {
  const separator = ruleId.lastIndexOf('/');
  return separator === -1
    ? [CORE, ruleId]
    : [ruleId.slice(0, separator), ruleId.slice(separator + 1)];
}

/** ESLint takes two plugins of one name as long as no file gets both. */
export function pluginCopies(entries: readonly Linter.Config[]): PluginCopies {
  const pairs = entries.flatMap(({ plugins }) => Object.entries(plugins ?? {}));
  const byName = new Map(
    [...Map.groupBy(pairs, ([name]) => name)].map(([name, group]) => [
      name,
      [...new Set(group.map(([, plugin]) => plugin))],
    ]),
  );
  return {
    definitions(ruleId) {
      const [pluginName, name] = splitRuleId(ruleId);
      const copies = byName.get(pluginName) ?? [];
      if (copies.length === 0) {
        return [{ name: ruleId, copy: 0, rule: undefined, plugins: {} }];
      }
      return copies.map((plugin, copy) => ({
        name: copies.length === 1 ? ruleId : `${ruleId}#${String(copy)}`,
        copy,
        rule: fieldOf(fieldOf(plugin, 'rules'), name),
        plugins: pluginName === CORE ? {} : { [pluginName]: plugin },
      }));
    },
    meant: ({ plugins }) =>
      Object.fromEntries(
        Object.entries(plugins ?? {}).flatMap(([name, plugin]) => {
          const copies = byName.get(name) ?? [];
          return copies.length > 1 ? [[name, copies.indexOf(plugin)]] : [];
        }),
      ),
  };
}
