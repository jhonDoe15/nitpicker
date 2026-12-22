import path from 'node:path';
import { chainOf } from '../traversal.mts';
import { numberOr } from '../values/readers.mts';
import { byText } from '../text-order/by-text.mts';
import type { TreeListing, TreeSources } from './project-files-types.mts';
import { seededTree } from './seeded/seeded-trees.mts';
import { foldersUnder } from './folders/walked-folders.mts';
import { rootAddsOnlyIgnored } from './folders/root-entries.mts';
import { withinRelistLimit } from './folders/relist-limit.mts';
import { hasStampedEntries, isRunFile, stampedDigest, timeOf } from './folders/entry-digests.mts';
import {
  type ListingStore,
  listingStoreIn,
  type StampedListing,
  stampedPaths,
  STORED_LISTINGS_VARIABLE,
} from './stored/stored-listings.mts';
import { hasRepositoryMarker } from './tree-walk.mts';

const COARSE_RACY_WINDOW_MS = 1000;
const FINE_RACY_WINDOW_MS = 50;
const WHOLE_SECOND_MS = 1000;
const ROOT_DIRECTORY = '.';

type Stamped = StampedListing;

type Listed = {
  readonly tree: TreeListing;
  readonly startedAt: number;
  readonly walked: readonly string[];
  readonly known?: ReadonlyMap<string, number>;
  readonly digests?: ReadonlyMap<string, string | undefined>;
};

const trees = new Map<string, Stamped>();

function foldersOf(files: readonly string[]): string[] {
  const parents = new Set(files.map((file) => path.posix.dirname(file)));
  const chains = [...parents].flatMap((parent) =>
    chainOf(parent, (current: string) =>
      current === ROOT_DIRECTORY ? undefined : path.posix.dirname(current),
    ),
  );
  return [...new Set([ROOT_DIRECTORY, ...chains])];
}

function absoluteOf(top: string, relative: string): string {
  return path.join(top, ...relative.split('/'));
}

function racyWindowOf(time: number): number {
  return time % WHOLE_SECOND_MS === 0 ? COARSE_RACY_WINDOW_MS : FINE_RACY_WINDOW_MS;
}

function isRacy(time: number, stampedAt: number): boolean {
  return time >= stampedAt - racyWindowOf(time);
}

function isWithin(folder: string, folders: readonly string[]): boolean {
  return folders.some((outer) => folder === outer || folder.startsWith(`${outer}/`));
}

function walkedFolders(
  top: string,
  ignored: TreeSources['ignored'],
  starts: readonly string[],
): string[] {
  if (ignored === undefined) {
    return [];
  }
  return starts.flatMap((start) => {
    const skipped = new Set(ignored(top, start === ROOT_DIRECTORY ? undefined : start));
    if (isWithin(start, [...skipped])) {
      return [start];
    }
    return foldersUnder(
      {
        top,
        isSkipped: (relative) =>
          skipped.has(relative) ||
          isRunFile(relative) ||
          hasRepositoryMarker(absoluteOf(top, relative)),
      },
      start,
    );
  });
}

function stamped(top: string, listed: Listed): Stamped {
  const { tree, startedAt, walked, known = new Map<string, number>() } = listed;
  const folders = [...new Set([...foldersOf(tree.files), ...walked])];
  const paths = stampedPaths(top, tree, folders);
  const times = paths.map((file) => known.get(file) ?? timeOf(file));
  const digests = folders.map((folder, index) => {
    const time = numberOr(times[index], -1);
    return (
      listed.digests?.get(folder) ??
      stampedDigest({
        folder: absoluteOf(top, folder),
        time,
        isSettled: !isRacy(time, startedAt),
      })
    );
  });
  return { tree, folders, digests, paths, times, stampedAt: startedAt };
}

function changedIndexes(entry: Stamped, now: readonly number[]): number[] {
  return now.flatMap((time, index) =>
    time === entry.times[index] && !isRacy(time, entry.stampedAt) ? [] : [index],
  );
}

function touchesSubmodule(top: string, tree: TreeListing, folders: readonly string[]): boolean {
  return folders.some((folder) => {
    const absolute = absoluteOf(top, folder);
    return [...tree.submodules].some(
      (submodule) =>
        submodule === absolute ||
        submodule.startsWith(`${absolute}${path.sep}`) ||
        absolute.startsWith(`${submodule}${path.sep}`),
    );
  });
}

function patched(
  { top, tree, relist }: { top: string; tree: TreeListing; relist: TreeSources['relist'] },
  folders: readonly string[],
): TreeListing | undefined {
  if (folders.length === 0) {
    return tree;
  }
  const relisted = folders.map((folder) => relist(top, folder));
  const listed = relisted.filter((found) => found !== undefined);
  if (listed.length !== relisted.length) {
    return undefined;
  }
  const prefixes = folders.map((folder) => `${folder}/`);
  function outside(file: string): boolean {
    return !prefixes.some((prefix) => file.startsWith(prefix));
  }
  const entries = listed.flat();
  return {
    ...tree,
    files: [...tree.files.filter(outside), ...entries.map(({ file }) => file)].toSorted(byText),
    links: new Set([
      ...[...tree.links].filter(outside),
      ...entries.filter(({ kind }) => kind === 'link').map(({ file }) => file),
    ]),
  };
}

type Observed = readonly (readonly [string, number])[];

type Relisting = {
  readonly top: string;
  readonly entry: Stamped;
  readonly sources: TreeSources;
};

function relisted(
  { top, entry, sources }: Relisting,
  folders: readonly string[],
  observed: Observed,
): Stamped | undefined {
  const startedAt = Date.now();
  const tree = patched({ top, tree: entry.tree, relist: sources.relist }, folders);
  if (tree === undefined) {
    return undefined;
  }
  const prefixes = folders.map((folder) => `${absoluteOf(top, folder)}${path.sep}`);
  const known = new Map<string, number>(
    observed.filter(
      ([file]) => !prefixes.some((prefix) => `${file}${path.sep}`.startsWith(prefix)),
    ),
  );
  const kept = entry.folders.flatMap((folder, index): [string, string | undefined][] =>
    isWithin(folder, folders) ? [] : [[folder, entry.digests[index]]],
  );
  const walked = [
    ...kept.map(([folder]) => folder),
    ...walkedFolders(top, sources.ignored, folders),
  ];
  return stamped(top, { tree, startedAt, walked, known, digests: new Map(kept) });
}

function refreshed({ top, entry, sources }: Relisting): Stamped | undefined {
  const observed = entry.paths.map((file) => [file, timeOf(file)] as const);
  const changed = changedIndexes(
    entry,
    observed.map(([, time]) => time),
  );
  if (changed.length === 0) {
    return entry;
  }
  if (changed.some((index) => index >= entry.folders.length)) {
    return undefined;
  }
  const touched = entry.folders.filter(
    (folder, index) =>
      changed.includes(index) && !hasStampedEntries(absoluteOf(top, folder), entry.digests[index]),
  );
  const settled =
    touched.includes(ROOT_DIRECTORY) && rootAddsOnlyIgnored(top, entry, sources.ignored);
  const folders = withinRelistLimit(
    settled ? touched.filter((folder) => folder !== ROOT_DIRECTORY) : touched,
  );
  if (folders.includes(ROOT_DIRECTORY) || touchesSubmodule(top, entry.tree, folders)) {
    return undefined;
  }
  return relisted({ top, entry, sources }, folders, observed);
}

function loaded(top: string, sources: TreeSources): Stamped | undefined {
  const startedAt = Date.now();
  const tree = sources.load(top);
  return tree === undefined
    ? undefined
    : stamped(top, {
        tree,
        startedAt,
        walked: walkedFolders(top, sources.ignored, [ROOT_DIRECTORY]),
      });
}

export type Listing = {
  readonly previous: StampedListing | undefined;
  readonly sources: TreeSources;
  readonly store: ListingStore;
};

export function currentListing(
  top: string,
  { previous, sources, store }: Listing,
): StampedListing | undefined {
  const entry = previous ?? store.read(top);
  const kept = entry === undefined ? undefined : refreshed({ top, entry, sources });
  const current = kept ?? loaded(top, sources);
  if (current !== undefined && current !== entry) {
    store.write(top, current);
  }
  return current;
}

function remembered(top: string, current: Stamped | undefined): TreeListing | undefined {
  if (current === undefined) {
    trees.delete(top);
    return undefined;
  }
  trees.set(top, current);
  return current.tree;
}

export function storeFreshListing(top: string, sources: TreeSources): TreeListing | undefined {
  Atomics.wait(
    new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)),
    0,
    0,
    racyWindowOf(timeOf(top)) + 1,
  );
  const current = loaded(top, sources);
  if (current !== undefined) {
    listingStoreIn(process.env[STORED_LISTINGS_VARIABLE]).write(top, current);
  }
  return remembered(top, current);
}

const checkedWhileFrozen: { tops: Set<string> | undefined } = { tops: undefined };

/**
 * Runs `read` with each repository listing checked once, at its first lookup inside `read` that
 * finds one, and reused for every later lookup. For a phase that only reads a tree nothing writes
 * to any more, such as reading tool reports after the build exited: a file written during `read`
 * is not seen. A lookup that finds no listing is not remembered, so the next one tries again.
 */
export function withFrozenListings<T>(read: () => T): T {
  const outer = checkedWhileFrozen.tops;
  checkedWhileFrozen.tops = outer ?? new Set();
  try {
    return read();
  } finally {
    checkedWhileFrozen.tops = outer;
  }
}

export function cachedTree(top: string, sources: TreeSources): TreeListing | undefined {
  const seeded = seededTree(top);
  if (seeded !== undefined) {
    return seeded;
  }
  if (checkedWhileFrozen.tops?.has(top) === true) {
    return trees.get(top)?.tree;
  }
  const store = listingStoreIn(process.env[STORED_LISTINGS_VARIABLE]);
  const tree = remembered(top, currentListing(top, { previous: trees.get(top), sources, store }));
  if (tree !== undefined) {
    checkedWhileFrozen.tops?.add(top);
  }
  return tree;
}
