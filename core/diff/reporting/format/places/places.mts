import { addToGroup } from '../../../../../shared/lists/lists.mts';
import { fieldOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import type { Advised } from './advice.mts';

export type Place = {
  readonly path: string;
  readonly name: string | undefined;
  readonly startLine: number;
  readonly endLine: number;
  readonly entries: readonly Advised[];
};

export type PlacedFile = { readonly path: string; readonly places: readonly Place[] };

function placeOf(path: string, entries: readonly Advised[]): Place {
  const span = entries[0]?.finding['enclosingFunction'];
  return {
    path,
    name: span === undefined ? undefined : textOf(fieldOf(span, 'name')),
    startLine: numberOr(fieldOf(span, 'startLine'), 0),
    endLine: numberOr(fieldOf(span, 'endLine'), 0),
    entries,
  };
}

function placesOf(path: string, entries: readonly Advised[]): Place[] {
  const groups = new Map<string, Advised[]>();
  for (const entry of entries) {
    const span = entry.finding['enclosingFunction'];
    const key = ['startLine', 'endLine', 'name'].map((field) => textOf(fieldOf(span, field) ?? ''));
    addToGroup(groups, key.join('\0'), entry);
  }
  return [...groups.values()]
    .map((group) => placeOf(path, group))
    .toSorted((left, right) => left.startLine - right.startLine);
}

export function placedFiles(entries: readonly Advised[]): PlacedFile[] {
  const files = new Map<string, Advised[]>();
  for (const entry of entries) {
    addToGroup(files, textOf(entry.finding.path), entry);
  }
  return [...files].map(([path, own]) => ({ path, places: placesOf(path, own) }));
}

export function placeTitle({ name, startLine, endLine }: Place): string | undefined {
  if (name === undefined) {
    return undefined;
  }
  const shown = name.startsWith('<') ? 'callback' : name;
  return startLine === endLine
    ? `${shown} (line ${String(startLine)})`
    : `${shown} (lines ${String(startLine)}-${String(endLine)})`;
}
