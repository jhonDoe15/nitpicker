import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { readZipOrFailure } from '../../../../../shared/archives/zip-entries.mts';

const PROCESSOR_SERVICE = 'META-INF/services/javax.annotation.processing.Processor';

export function entryHolds(entry: string, name: string): boolean {
  if (!existsSync(entry)) {
    return false;
  }
  if (statSync(entry).isDirectory()) {
    const base = path.resolve(entry);
    const full = path.resolve(base, name);
    if (!full.startsWith(base + path.sep)) {
      return false;
    }
    return existsSync(full);
  }
  const read = readZipOrFailure(entry);
  return read.kind !== 'zip' || read.zip.names.has(name);
}

/** Whether any entry of a processor path declares an annotation processor. */
export function entriesRunProcessors(entries: readonly string[]): boolean {
  return entries.some((entry) => entryHolds(entry, PROCESSOR_SERVICE));
}
