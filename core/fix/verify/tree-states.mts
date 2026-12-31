import { rm } from 'node:fs/promises';
import { locate } from '../dry-run/journal.mts';
import { currentOf, restoreOne, restoreUnlessEdited, savedOf } from '../dry-run/restore.mts';
import type { Journal, Original } from '../dry-run/journal-types.mts';
import { restoreIndex } from '../engine/edits/untrack.mts';

type Saved = { readonly name: string; readonly file: string; readonly original: Original };

function savedStates(journal: Journal, names: readonly string[]): Saved[] {
  return names
    .map((name) => ({ name, ...locate(journal.projectRoot, name) }))
    .flatMap(({ name, file }) => {
      const original = file === undefined ? undefined : journal.originals.get(file);
      return file === undefined || original === undefined ? [] : [{ name, file, original }];
    });
}

export function restoreFiles(journal: Journal, names: readonly string[]): string[] {
  const edited = new Set<string>();
  for (const { name, file, original } of savedStates(journal, names)) {
    if (restoreUnlessEdited(file, original, journal.fixed.get(file))) {
      journal.fixed.set(file, savedOf(original) ?? { gone: true });
    } else {
      edited.add(name);
    }
  }
  const listings = names
    .filter((name) => !edited.has(name))
    .flatMap((name) => journal.indexListings.get(name) ?? []);
  restoreIndex(journal.projectRoot, listings);
  return [...edited];
}

export async function withOriginals<Result>(
  journal: Journal,
  names: readonly string[],
  run: () => Promise<Result>,
): Promise<Result> {
  const saved = savedStates(journal, names).map((entry) => ({
    ...entry,
    current: currentOf(entry.file),
  }));
  try {
    for (const { file, original } of saved) {
      restoreOne(file, original);
    }
    return await run();
  } finally {
    for (const { file, current } of saved) {
      if (current === undefined) {
        await rm(file, { force: true });
      } else {
        restoreOne(file, current);
      }
    }
  }
}
