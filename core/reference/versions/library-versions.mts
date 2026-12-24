import {
  behavioursOfRule,
  ruledIds,
} from '../../../shared/library-behaviours/library-behaviours.mts';
import { textOf } from '../../../shared/values/readers.mts';

type Entry = Readonly<Record<string, unknown>>;

export function withLibraryVersions(entry: Entry): Entry {
  const behaviours = behavioursOfRule(textOf(entry['id']));
  if (behaviours.length === 0) {
    return entry;
  }
  const versions = behaviours
    .map(
      ({ library, versions: range, behaviour, otherwise }) =>
        `\`${library}\` \`${range}\`: ${behaviour} (${otherwise}).`,
    )
    .join(' ');
  return { ...entry, versions };
}

export function unknownRuleProblems(
  entries: readonly Entry[],
  ruleIds: readonly string[] = ruledIds(),
): string[] {
  const known = new Set(entries.map(({ id }) => id));
  return ruleIds
    .filter((id) => !known.has(id))
    .map((id) => `shared/library-behaviours/behaviours.json names the unknown rule ${id}`);
}
