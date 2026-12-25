import { createHash, randomUUID } from 'node:crypto';
import { readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fieldOf, listOf, parseJson } from '../../values/readers.mts';
import type { TreeListing } from '../project-files-types.mts';

export const STORED_LISTINGS_VARIABLE = 'NITPICKER_PROJECT_LISTINGS';

export const STORED_LISTINGS_OFF = 'off';

const FORMAT = 3;
const IGNORE_FILE = '.gitignore';

export type StampedListing = {
  readonly tree: TreeListing;
  readonly folders: string[];
  readonly digests: string[];
  readonly rootFolders: string[];
  readonly paths: string[];
  readonly places: string[];
  readonly times: number[];
  readonly stampedAt: number;
  /** When the files were last read from git, which looks that only move times leave as it was. */
  readonly listedAt: number;
};

export function latestOf(
  own: StampedListing | undefined,
  stored: StampedListing | undefined,
): StampedListing | undefined {
  if (own === undefined || stored === undefined) {
    return own ?? stored;
  }
  return stored.listedAt > own.listedAt ? stored : own;
}

export type ListingStore = {
  readonly read: (top: string) => StampedListing | undefined;
  readonly write: (top: string, listing: StampedListing) => void;
};

function isIgnoreFile(file: string): boolean {
  return file === IGNORE_FILE || file.endsWith(`/${IGNORE_FILE}`);
}

export function absoluteIn(top: string, relative: string): string {
  return relative === '.' ? top : `${top}${path.sep}${relative.replaceAll('/', path.sep)}`;
}

type StampedPlaces = Pick<StampedListing, 'paths' | 'places'>;

/**
 * What a listing stamps: its folders first, then the ignore files, then the files of git, each with
 * the folder it speaks for.
 */
export function stampedPlaces(
  top: string,
  tree: TreeListing,
  folders: readonly string[],
): StampedPlaces {
  const ignoreFiles = tree.files.filter(isIgnoreFile);
  return {
    paths: [
      ...[...folders, ...ignoreFiles].map((relative) => absoluteIn(top, relative)),
      ...tree.gitPaths,
    ],
    places: [
      ...folders,
      ...ignoreFiles.map((file) => path.posix.dirname(file)),
      ...tree.gitPaths.map(() => '.'),
    ],
  };
}

const NO_STORE: ListingStore = { read: () => undefined, write: () => undefined };

function isText(item: unknown): item is string {
  return typeof item === 'string';
}

function isNumber(item: unknown): item is number {
  return typeof item === 'number';
}

function itemsIn<Item>(
  value: unknown,
  accepts: (item: unknown) => item is Item,
): Item[] | undefined {
  const items = listOf(value);
  return Array.isArray(value) && items.every(accepts) ? items.filter(accepts) : undefined;
}

const TEXT_LISTS = [
  'files',
  'links',
  'submodules',
  'gitPaths',
  'folders',
  'digests',
  'rootFolders',
] as const;
type TextLists = Readonly<Record<(typeof TEXT_LISTS)[number], string[]>>;

function isStoredFor(record: unknown, top: string): boolean {
  return fieldOf(record, 'format') === FORMAT && fieldOf(record, 'top') === top;
}

function textListsOf(record: unknown): TextLists | undefined {
  const [files, links, submodules, gitPaths, folders, digests, rootFolders] = TEXT_LISTS.map(
    (name) => itemsIn(fieldOf(record, name), isText),
  );
  return files && links && submodules && gitPaths && folders && digests && rootFolders
    ? { files, links, submodules, gitPaths, folders, digests, rootFolders }
    : undefined;
}

function listingOf(record: unknown, top: string): StampedListing | undefined {
  const lists = isStoredFor(record, top) ? textListsOf(record) : undefined;
  const times = itemsIn(fieldOf(record, 'times'), isNumber);
  const stampedAt = fieldOf(record, 'stampedAt');
  if (lists === undefined || times === undefined || typeof stampedAt !== 'number') {
    return undefined;
  }
  const { files, links, submodules, gitPaths, folders, digests, rootFolders } = lists;
  const tree = { files, links: new Set(links), submodules: new Set(submodules), gitPaths };
  const { paths, places } = stampedPlaces(top, tree, folders);
  return times.length === paths.length && digests.length === folders.length
    ? { tree, folders, digests, rootFolders, paths, places, times, stampedAt, listedAt: stampedAt }
    : undefined;
}

function recordOf(
  top: string,
  { tree, folders, digests, rootFolders, times, stampedAt }: StampedListing,
): object {
  return {
    format: FORMAT,
    top,
    files: tree.files,
    links: [...tree.links],
    submodules: [...tree.submodules],
    gitPaths: tree.gitPaths,
    folders,
    digests,
    rootFolders,
    times,
    stampedAt,
  };
}

function fileOf(directory: string, top: string): string {
  return path.join(directory, `${createHash('sha256').update(top).digest('hex')}.json`);
}

type StoredRecord = { readonly record: unknown } | { readonly kind: 'unreadable' };

type Written = { readonly kind: 'stored' | 'not-stored' };

function storedRecord(file: string): StoredRecord {
  try {
    return { record: parseJson(readFileSync(file, 'utf8')) };
  } catch {
    return { kind: 'unreadable' };
  }
}

function readStored(file: string, top: string): StampedListing | undefined {
  const stored = storedRecord(file);
  return 'record' in stored ? listingOf(stored.record, top) : undefined;
}

function writeStored(file: string, top: string, listing: StampedListing): Written {
  const partial = `${file}.${randomUUID()}.partial`;
  try {
    writeFileSync(partial, JSON.stringify(recordOf(top, listing)));
    renameSync(partial, file);
    return { kind: 'stored' };
  } catch {
    rmSync(partial, { force: true });
    return { kind: 'not-stored' };
  }
}

export function listingStoreIn(directory: string | undefined): ListingStore {
  if (directory === undefined || directory === '' || directory === STORED_LISTINGS_OFF) {
    return NO_STORE;
  }
  return {
    read: (top) => readStored(fileOf(directory, top), top),
    write: (top, listing) => {
      writeStored(fileOf(directory, top), top, listing);
    },
  };
}
