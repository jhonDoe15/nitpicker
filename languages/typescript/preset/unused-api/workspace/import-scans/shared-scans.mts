import { mkdirSync, readdirSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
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

const PART = '.jsonl';
const LINE_BREAK = '\n';
const known = new Map<string, ScanEntry>();
const readParts = new Set<string>();
let written = 0;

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

function partsOf(folder: string): string[] {
  try {
    return readdirSync(folder).filter((name) => name.endsWith(PART));
  } catch {
    return [];
  }
}

function partEntries(file: string): ScanEntry[] | undefined {
  try {
    return readFileSync(file, 'utf8')
      .split(LINE_BREAK)
      .flatMap((line) => {
        const entry = line === '' ? undefined : entryOf(parseJson(line));
        return entry === undefined ? [] : [entry];
      });
  } catch {
    return undefined;
  }
}

/** The scans this process or another one of the run has recorded, by file. The run folder is a cache only. */
export function knownScans(folder: string | undefined): ReadonlyMap<string, ScanEntry> {
  if (folder === undefined) {
    return known;
  }
  for (const name of partsOf(folder).filter((part) => !readParts.has(part))) {
    const entries = partEntries(path.join(folder, name));
    if (entries !== undefined) {
      readParts.add(name);
      for (const entry of entries) {
        known.set(entry.file, entry);
      }
    }
  }
  return known;
}

/** Records new scans for this process and, through the run's folder, for the other projects of the run. */
export function recordScans(folder: string | undefined, entries: readonly ScanEntry[]): void {
  for (const entry of entries) {
    known.set(entry.file, entry);
  }
  if (folder === undefined || entries.length === 0) {
    return;
  }
  written += 1;
  const name = `${String(process.pid)}-${String(written)}`;
  const lines = entries.map(
    (entry) => `${JSON.stringify({ ...entry, size: Number(entry.size) })}\n`,
  );
  try {
    mkdirSync(folder, { recursive: true });
    writeFileSync(path.join(folder, `${name}.part`), lines.join(''));
    renameSync(path.join(folder, `${name}.part`), path.join(folder, `${name}${PART}`));
    readParts.add(`${name}${PART}`);
  } catch {
    return;
  }
}
