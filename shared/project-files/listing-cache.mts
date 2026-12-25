import path from 'node:path';
import { textOf } from '../values/readers.mts';
import { byText } from '../text-order/by-text.mts';
import type { TreeListing, TreeSources } from './project-files-types.mts';
import { seededTree } from './seeded/seeded-trees.mts';
import { filesUnderFolder, foldersOf } from './folders/files-under.mts';
import { foldersUnder } from './folders/walked-folders.mts';
import { rootAddsOnlyIgnored } from './folders/root-entries.mts';
import { withinRelistLimit } from './folders/relist-limit.mts';
import {
  folderMarks,
  hasStampedEntries,
  isRunFile,
  racyWindowOf,
  timeOf,
} from './folders/entry-digests.mts';
import {
  latestOf,
  type ListingStore,
  listingStoreIn,
  type StampedListing,
  STORED_LISTINGS_VARIABLE,
} from './stored/stored-listings.mts';
import { isCheckedWhileFrozen, markCheckedWhileFrozen } from './scope/frozen-checks.mts';
import { changedIndexes, observedNow, retimed, withoutFolders } from './scope/observed-times.mts';
import { absoluteOf, stamped } from './scope/stamped-listing.mts';
import { isWithinAny, WHOLE_TREE } from './scope/scoped-paths.mts';
import { hasRepositoryMarker, touchesSubmodule } from './tree-walk.mts';

const ROOT_DIRECTORY = '.';

const trees = new Map<string, StampedListing>();

function walkedFolders(
  top: string,
  ignored: TreeSources['ignored'],
  starts: readonly string[],
): string[] {
  if (ignored === undefined || starts.length === 0) {
    return [];
  }
  const skipped = new Set(ignored(top, starts.includes(ROOT_DIRECTORY) ? undefined : starts));
  return starts.flatMap((start) => {
    if (isWithinAny(start, [...skipped])) {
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

function patched(
  { top, tree, relist }: { top: string; tree: TreeListing; relist: TreeSources['relist'] },
  folders: readonly string[],
): TreeListing | undefined {
  const entries = relist(top, folders);
  if (entries === undefined) {
    return undefined;
  }
  const prefixes = folders.map((folder) => `${folder}/`);
  function outside(file: string): boolean {
    return !prefixes.some((prefix) => file.startsWith(prefix));
  }
  return {
    ...tree,
    files: [...tree.files.filter(outside), ...entries.map(({ file }) => file)].toSorted(byText),
    links: new Set([
      ...[...tree.links].filter(outside),
      ...entries.filter(({ kind }) => kind === 'link').map(({ file }) => file),
    ]),
  };
}

type Relisting = {
  readonly top: string;
  readonly entry: StampedListing;
  readonly sources: TreeSources;
};

function relisted(
  { top, entry, sources }: Relisting,
  folders: readonly string[],
): StampedListing | undefined {
  const tree = patched({ top, tree: entry.tree, relist: sources.relist }, folders);
  if (tree === undefined) {
    return undefined;
  }
  const kept = withoutFolders(entry, folders);
  const listed = folders.flatMap((folder) => filesUnderFolder(tree.files, folder));
  const walked = walkedFolders(top, sources.ignored, folders);
  return stamped(top, {
    tree,
    startedAt: entry.stampedAt,
    rootFolders: entry.rootFolders,
    folders: [...kept.folders, ...foldersOf(listed), ...walked],
    kept,
  });
}

/** The folders that must be listed again, or undefined when only a whole new listing will do. */
function foldersToRelist(
  { top, entry, sources }: Relisting,
  changed: ReadonlySet<number>,
): string[] | undefined {
  if ([...changed].some((index) => index >= entry.folders.length)) {
    return undefined;
  }
  const touched = [...changed]
    .filter(
      (index) =>
        !hasStampedEntries(absoluteOf(top, textOf(entry.folders[index])), entry.digests[index]),
    )
    .map((index) => textOf(entry.folders[index]));
  const settled =
    touched.includes(ROOT_DIRECTORY) && rootAddsOnlyIgnored(top, entry, sources.ignored);
  const folders = withinRelistLimit(
    settled ? touched.filter((folder) => folder !== ROOT_DIRECTORY) : touched,
  );
  return folders.includes(ROOT_DIRECTORY) || touchesSubmodule(top, entry.tree.submodules, folders)
    ? undefined
    : folders;
}

function loaded(top: string, sources: TreeSources): StampedListing | undefined {
  const startedAt = Date.now();
  const rootFolders = folderMarks(top);
  const tree = sources.load(top);
  return tree === undefined
    ? undefined
    : stamped(top, {
        tree,
        startedAt,
        rootFolders,
        folders: [
          ...foldersOf(tree.files),
          ...walkedFolders(top, sources.ignored, [ROOT_DIRECTORY]),
        ],
      });
}

type Look = {
  readonly entry: StampedListing;
  readonly folders: string[] | undefined;
};

/** The listing with the times of now, and the folders it is out of date for. */
function lookedAt(relisting: Relisting, scope: string): Look {
  const { entry } = relisting;
  const observed = observedNow(entry, scope);
  const changed = changedIndexes(entry, observed);
  return changed.size === 0
    ? { entry, folders: [] }
    : { entry: retimed(entry, observed), folders: foldersToRelist(relisting, changed) };
}

export type Listing = {
  readonly previous: StampedListing | undefined;
  readonly sources: TreeSources;
  readonly store: ListingStore;
  /** The folder the caller asks about. Changes elsewhere are left for whoever asks about them. */
  readonly scope?: string;
};

export function currentListing(
  top: string,
  { previous, sources, store, scope = WHOLE_TREE }: Listing,
): StampedListing | undefined {
  const own = previous && lookedAt({ top, entry: previous, sources }, scope);
  if (own?.folders?.length === 0) {
    return own.entry;
  }
  const latest = latestOf(previous, store.read(top));
  const look =
    latest === previous ? own : latest && lookedAt({ top, entry: latest, sources }, scope);
  if (look?.folders?.length === 0) {
    return look.entry;
  }
  const current =
    (look?.folders && relisted({ top, entry: look.entry, sources }, look.folders)) ??
    loaded(top, sources);
  if (current !== undefined) {
    store.write(top, current);
  }
  return current;
}

function remembered(top: string, current: StampedListing | undefined): TreeListing | undefined {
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

export function cachedTree(
  top: string,
  sources: TreeSources,
  scope: string = WHOLE_TREE,
): TreeListing | undefined {
  const seeded = seededTree(top);
  if (seeded !== undefined) {
    return seeded;
  }
  if (isCheckedWhileFrozen(top, scope)) {
    return trees.get(top)?.tree;
  }
  const store = listingStoreIn(process.env[STORED_LISTINGS_VARIABLE]);
  const tree = remembered(
    top,
    currentListing(top, { previous: trees.get(top), sources, store, scope }),
  );
  if (tree !== undefined) {
    markCheckedWhileFrozen(top, scope);
  }
  return tree;
}
