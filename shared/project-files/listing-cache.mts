import type { Dirent } from 'node:fs';
import { textOf } from '../values/readers.mts';
import { byText } from '../text-order/by-text.mts';
import { frozenTreeAhead, listingsAhead } from './ahead/started-listing.mts';
import type { TreeListing, TreeSources } from './project-files-types.mts';
import { seededTree } from './seeded/seeded-trees.mts';
import { filesUnderFolder, foldersOf } from './folders/files-under.mts';
import { foldersUnder, type FolderWalk } from './folders/walked-folders.mts';
import { linksAddedAtRoot } from './folders/root-entries.mts';
import { withinRelistLimit } from './folders/relist-limit.mts';
import {
  folderMarks,
  hasStampedEntries,
  isRunFile,
  settledTime,
} from './folders/entry-digests.mts';
import {
  absoluteIn,
  latestOf,
  type ListingStore,
  listingStoreIn,
  type StampedListing,
  STORED_LISTINGS_VARIABLE,
} from './stored/stored-listings.mts';
import { freezeTree, frozenTree } from './scope/frozen-checks.mts';
import { changedIndexes, observedNow, retimed, withoutFolders } from './scope/observed-times.mts';
import { stamped } from './scope/stamped-listing.mts';
import { isWithinAny, WHOLE_TREE } from './scope/scoped-paths.mts';
import { touchesSubmodule } from './tree-walk.mts';

const trees = new Map<string, StampedListing>();

function walkedFolders(
  top: string,
  ignored: TreeSources['ignored'],
  { starts, onRead }: Pick<FolderWalk, 'onRead'> & { readonly starts: readonly string[] },
): string[] {
  if (ignored === undefined || starts.length === 0) {
    return [];
  }
  const ignoredFolders = ignored(top, starts.includes(WHOLE_TREE) ? undefined : starts);
  if (ignoredFolders === undefined) {
    return [];
  }
  const skipped = new Set(ignoredFolders);
  return starts.flatMap((start) => {
    if (isWithinAny(start, [...skipped])) {
      return [start];
    }
    return foldersUnder(
      {
        top,
        isSkipped: (relative) => skipped.has(relative) || isRunFile(relative),
        ...(onRead === undefined ? {} : { onRead }),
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
  const walked = walkedFolders(top, sources.ignored, { starts: folders });
  return stamped(top, {
    tree,
    startedAt: entry.stampedAt,
    rootFolders: entry.rootFolders,
    folders: [...kept.folders, ...foldersOf(listed), ...walked],
    kept,
  });
}

function foldersToRelist(
  { top, entry }: Pick<Relisting, 'top' | 'entry'>,
  touched: readonly string[],
): string[] | undefined {
  const folders = withinRelistLimit(touched);
  return folders.includes(WHOLE_TREE) || touchesSubmodule(top, entry.tree.submodules, folders)
    ? undefined
    : folders;
}

function withLinks(entry: StampedListing, links: readonly string[]): StampedListing {
  const { tree } = entry;
  return links.length === 0
    ? entry
    : {
        ...entry,
        tree: {
          ...tree,
          files: [...tree.files, ...links].toSorted(byText),
          links: new Set([...tree.links, ...links]),
        },
      };
}

function withRootKept({ top, sources }: Omit<Relisting, 'entry'>, look: Look): Look {
  const { entry, touched } = look;
  const links =
    touched?.includes(WHOLE_TREE) === true
      ? linksAddedAtRoot(top, entry, sources.ignoredEntries)
      : undefined;
  return links === undefined
    ? look
    : {
        entry: withLinks(entry, links),
        touched: touched?.filter((folder) => folder !== WHOLE_TREE),
      };
}

function loaded(
  top: string,
  sources: TreeSources,
  startedAt: number = Date.now(),
): StampedListing | undefined {
  const rootFolders = folderMarks(top);
  const read = new Map<string, readonly Dirent[]>();
  const walked = walkedFolders(top, sources.ignored, {
    starts: [WHOLE_TREE],
    onRead: (folder, entries) => {
      read.set(folder, entries);
    },
  });
  const tree = sources.load(top, read);
  return tree === undefined
    ? undefined
    : stamped(top, {
        tree,
        startedAt,
        rootFolders,
        folders: [...foldersOf(tree.files), ...walked],
        read,
      });
}

type Look = {
  readonly entry: StampedListing;
  readonly touched: readonly string[] | undefined;
};

function touchedFolders(
  top: string,
  entry: StampedListing,
  changed: ReadonlySet<number>,
): string[] | undefined {
  const indexes = [...changed];
  return indexes.some((index) => index >= entry.folders.length)
    ? undefined
    : indexes
        .map((index) => ({ folder: textOf(entry.folders[index]), digest: entry.digests[index] }))
        .filter(({ folder, digest }) => !hasStampedEntries(absoluteIn(top, folder), digest))
        .map(({ folder }) => folder);
}

function lookedAt(top: string, entry: StampedListing, scope: string): Look {
  const observed = observedNow(entry, scope);
  const changed = changedIndexes(entry, observed);
  return changed.size === 0
    ? { entry, touched: [] }
    : { entry: retimed(entry, observed), touched: touchedFolders(top, entry, changed) };
}

function broughtUpToDate(
  { top, sources }: Omit<Relisting, 'entry'>,
  look: Look,
): StampedListing | undefined {
  const { entry, touched } = withRootKept({ top, sources }, look);
  const folders = touched && foldersToRelist({ top, entry }, touched);
  return folders?.length === 0 ? entry : folders && relisted({ top, entry, sources }, folders);
}

export type Listing = {
  readonly previous: StampedListing | undefined;
  readonly sources: TreeSources;
  readonly store: ListingStore;
  /** The folder the caller asks about. Changes elsewhere are left for whoever asks about them. */
  readonly scope?: string;
};

function lookedAtKnown(
  top: string,
  entry: StampedListing | undefined,
  scope: string,
): Look | undefined {
  return entry && lookedAt(top, entry, scope);
}

function untouched(look: Look | undefined): StampedListing | undefined {
  return look?.touched?.length === 0 ? look.entry : undefined;
}

function renewed(
  top: string,
  look: Look | undefined,
  { sources, store }: Pick<Listing, 'sources' | 'store'>,
): StampedListing | undefined {
  const current = (look && broughtUpToDate({ top, sources }, look)) ?? loaded(top, sources);
  if (current !== undefined) {
    store.write(top, current);
  }
  return current;
}

export function currentListing(top: string, listing: Listing): StampedListing | undefined {
  const { previous, store, scope = WHOLE_TREE } = listing;
  const own = lookedAtKnown(top, previous, scope);
  const kept = untouched(own);
  if (kept !== undefined) {
    return kept;
  }
  const latest = latestOf(previous, store.read(top));
  const look = latest === previous ? own : lookedAtKnown(top, latest, scope);
  return untouched(look) ?? renewed(top, look, listing);
}

function remembered(top: string, current: StampedListing | undefined): TreeListing | undefined {
  if (current === undefined) {
    trees.delete(top);
    return undefined;
  }
  trees.set(top, current);
  return current.tree;
}

export function storeFreshListing(
  top: string,
  sources: TreeSources,
  startedAt: number = settledTime(top),
): TreeListing | undefined {
  const current = loaded(top, sources, startedAt);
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
  const seeded = seededTree(top, sources.load);
  if (seeded !== undefined) {
    return seeded;
  }
  const held = frozenTree(top, scope) ?? frozenTreeAhead(top);
  if (held !== undefined) {
    return held;
  }
  listingsAhead.settle(top);
  const store = listingStoreIn(process.env[STORED_LISTINGS_VARIABLE]);
  const tree = remembered(
    top,
    currentListing(top, { previous: trees.get(top), sources, store, scope }),
  );
  if (tree !== undefined) {
    freezeTree(top, { scope, tree });
  }
  return tree;
}
