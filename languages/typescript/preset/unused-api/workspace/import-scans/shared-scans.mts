import {
  closeSync,
  mkdirSync,
  openSync,
  readdirSync,
  readFileSync,
  renameSync,
  statSync,
  writeSync,
} from 'node:fs';
import path from 'node:path';
import {
  fieldOf,
  optionalText,
  parseJson,
  textsOf,
} from '../../../../../../shared/values/readers.mts';
import type { Scanned } from './scanned-text.mts';

export { IMPORT_SCANS_VARIABLE } from '../../../../../../shared/engine/import-scans/import-scans-folder.mts';

export type Stamp = { readonly size: string; readonly mtime: string | undefined };
export type ScanEntry = Stamp & Scanned & { readonly file: string };

export type RecordResult =
  { readonly kind: 'recorded' } | { readonly kind: 'unwritable-folder'; readonly reason: unknown };

type PartRead =
  | { readonly kind: 'read'; readonly entries: readonly ScanEntry[] }
  | { readonly kind: 'unreadable-part'; readonly reason: unknown };

type Listing =
  | { readonly kind: 'listed'; readonly names: readonly string[] }
  | { readonly kind: 'unlisted-folder'; readonly reason: unknown };

const PART = '.jsonl';
const RECORDED: RecordResult = { kind: 'recorded' };
export type ScanCache = {
  readonly known: Map<string, ScanEntry>;
  readonly readParts: Set<string>;
};

export function emptyScanCache(): ScanCache {
  return { known: new Map(), readParts: new Set() };
}

export function stampOf(file: string): Stamp | undefined {
  const stat = statSync(file, { bigint: true, throwIfNoEntry: false });
  return stat === undefined ? undefined : { size: String(stat.size), mtime: String(stat.mtimeNs) };
}

export function isCurrent(entry: Stamp, stamp: Stamp): boolean {
  return entry.mtime !== undefined && entry.size === stamp.size && entry.mtime === stamp.mtime;
}

export function entryOf(value: unknown): ScanEntry | undefined {
  const file = optionalText(fieldOf(value, 'file'));
  const size = fieldOf(value, 'size');
  if (file === undefined || typeof size !== 'number' || !Array.isArray(fieldOf(value, 'imports'))) {
    return undefined;
  }
  return {
    file,
    size: String(size),
    mtime: optionalText(fieldOf(value, 'mtime')),
    imports: textsOf(fieldOf(value, 'imports')),
    reexports: fieldOf(value, 'reexports') === true,
  };
}

function folderListing(folder: string): Listing {
  try {
    return { kind: 'listed', names: readdirSync(folder) };
  } catch (error) {
    return { kind: 'unlisted-folder', reason: error };
  }
}

function partsOf(folder: string): string[] {
  const listing = folderListing(folder);
  return listing.kind === 'listed' ? listing.names.filter((name) => name.endsWith(PART)) : [];
}

function partEntries(file: string): PartRead {
  try {
    const entries = readFileSync(file, 'utf8')
      .split(/\r?\n/u)
      .flatMap((line) => {
        const entry = line === '' ? undefined : entryOf(parseJson(line));
        return entry === undefined ? [] : [entry];
      });
    return { kind: 'read', entries };
  } catch (error) {
    return { kind: 'unreadable-part', reason: error };
  }
}

function readPart(cache: ScanCache, folder: string, name: string): readonly ScanEntry[] {
  const read = partEntries(path.join(folder, name));
  if (read.kind !== 'read') {
    return [];
  }
  cache.readParts.add(name);
  return read.entries;
}

/** The scans this process or another one of the run has recorded, by file. The run folder is a cache only. */
export function knownScans(
  cache: ScanCache,
  folder: string | undefined,
): ReadonlyMap<string, ScanEntry> {
  if (folder === undefined) {
    return cache.known;
  }
  const unread = partsOf(folder).filter((part) => !cache.readParts.has(part));
  for (const entry of unread.flatMap((name) => readPart(cache, folder, name))) {
    cache.known.set(entry.file, entry);
  }
  return cache.known;
}

/** Records new scans for this process and, through the run's folder, for the other projects of the run. */
export function recordScans(
  cache: ScanCache,
  folder: string | undefined,
  entries: readonly ScanEntry[],
): RecordResult {
  for (const entry of entries) {
    cache.known.set(entry.file, entry);
  }
  if (folder === undefined || entries.length === 0) {
    return RECORDED;
  }
  const name = `${String(process.pid)}-${String(cache.readParts.size)}`;
  try {
    mkdirSync(folder, { recursive: true });
    writePart(path.join(folder, `${name}.part`), entries);
    renameSync(path.join(folder, `${name}.part`), path.join(folder, `${name}${PART}`));
    cache.readParts.add(`${name}${PART}`);
    return RECORDED;
  } catch (error) {
    return { kind: 'unwritable-folder', reason: error };
  }
}

function writePart(file: string, entries: readonly ScanEntry[]): void {
  const descriptor = openSync(file, 'w');
  try {
    for (const entry of entries) {
      writeSync(descriptor, `${JSON.stringify({ ...entry, size: Number(entry.size) })}\n`);
    }
  } finally {
    closeSync(descriptor);
  }
}
