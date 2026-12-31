import { ESLint, type Linter } from 'eslint';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { type Accepted, acceptedOptions, type RuleOptions } from './accepted-options.mts';
import { entryData, refusedEntries } from './entry-data.mts';
import { metadataProjectsOf } from './metadata-projects.mts';
import { optionsOf } from '../../../../preset/eslint-plugin/type-identity/functional-engine.mts';
import { type Definition, type PluginCopies, pluginCopies } from './plugin-copies.mts';

/** An evaluated ESLint config for the engine, which works out what it means for each file. */
export type ConfigData = {
  /** The config as JSON, for a lint of these files: a pattern that is a function is asked about them. */
  readonly textFor: (files: readonly string[]) => string;
  readonly definition: (ruleId: string) => unknown;
};

type Asked = RuleOptions & { readonly definition: Definition; readonly round: string };

function writtenOptions(entries: readonly Linter.Config[]): Map<string, Map<string, unknown[]>> {
  const written = new Map<string, Map<string, unknown[]>>();
  for (const [ruleId, setting] of entries.flatMap(({ rules }) => Object.entries(rules ?? {}))) {
    const known = written.get(ruleId) ?? new Map([['[]', []]]);
    const options = optionsOf(setting);
    written.set(ruleId, known.set(JSON.stringify(options), [...options]));
  }
  return written;
}

function askedOf(entries: readonly Linter.Config[], { definitions }: PluginCopies): Asked[] {
  return [...writtenOptions(entries)].flatMap(([ruleId, written]) =>
    definitions(ruleId).flatMap((definition) =>
      [...written.values()].map((options, index) => ({
        ruleId,
        options,
        plugins: definition.plugins,
        definition,
        round: `${String(definition.copy)} ${String(index)}`,
      })),
    ),
  );
}

function isWorthTelling(accepted: Accepted): boolean {
  return (
    'refused' in accepted || JSON.stringify(accepted.runs) !== JSON.stringify(accepted.written)
  );
}

function toldBy(round: readonly Asked[], answers: readonly Accepted[]): [string, Accepted][] {
  return round.flatMap(({ definition }, index): [string, Accepted][] => {
    const accepted = answers[index];
    return accepted !== undefined && isWorthTelling(accepted) ? [[definition.name, accepted]] : [];
  });
}

async function acceptedByRule(asked: readonly Asked[]): Promise<Record<string, Accepted[]>> {
  const rounds = [...Map.groupBy(asked, ({ round }) => round).values()];
  const told: Record<string, Accepted[]> = {};
  for (const round of rounds) {
    for (const [name, accepted] of toldBy(round, await acceptedOptions(round))) {
      (told[name] ??= []).push(accepted);
    }
  }
  return told;
}

function rulesData(asked: readonly Asked[]): Record<string, unknown> {
  return Object.fromEntries(
    asked.map(({ definition: { name, rule } }) => {
      const meta = fieldOf(rule, 'meta');
      return [
        name,
        {
          needsTypes: fieldOf(fieldOf(meta, 'docs'), 'requiresTypeChecking') === true,
          messages: fieldOf(meta, 'messages') ?? {},
        },
      ];
    }),
  );
}

export async function configData(
  root: string,
  configured: readonly Linter.Config[],
): Promise<ConfigData> {
  const entries = [...ESLint.defaultConfig, ...configured];
  const copies = pluginCopies(entries);
  const asked = askedOf(entries, copies);
  const refused = await refusedEntries(entries);
  const shared = {
    accepted: await acceptedByRule(asked),
    rules: rulesData(asked),
    metadataProjects: metadataProjectsOf(entries),
  };
  return {
    textFor: (files) =>
      JSON.stringify({
        ...shared,
        entries: entries.map((entry, index) => ({
          ...entryData(entry, { root, files }),
          pluginCopies: copies.meant(entry),
          refused: refused[index],
        })),
      }),
    definition: (ruleId) => copies.definitions(ruleId)[0]?.rule,
  };
}
