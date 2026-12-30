import { textOf } from '../../../../../../shared/values/readers.mts';
import { escapeGlob } from '../../oxlint-translation.mts';
import type { Partition } from '../oxlint-shapes.mts';

/** What each file is linted with, one text per distinct set of rules, globals and settings. */
export function ruleSetsOf({ settings, files, overrides }: Partition): ReadonlyMap<string, string> {
  const byPattern = new Map(
    overrides.flatMap(({ files: patterns, globals, rules }) => {
      const ruleSet = JSON.stringify([settings, globals, rules]);
      return patterns.map((pattern) => [pattern, ruleSet] as const);
    }),
  );
  return new Map(files.map((file) => [file, textOf(byPattern.get(escapeGlob(file)))]));
}
