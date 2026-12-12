import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { readZipOrFailure } from '../../../../../shared/archives/zip-entries.mts';

const PROCESSOR_SERVICE = 'META-INF/services/javax.annotation.processing.Processor';
const ARCHIVE_NAME = /\.(?:jar|zip)$/iu;
const UNPROBED_NAME = /(?:\.jmod|^modules)$/u;

/**
 * Whether javac leaves the path entry out: a plain file whose name does not end in `.jar`, `.zip` or `.jmod`, is not
 * named `modules`, and does not open as a zip archive, such as the `pom.xml` Maven puts on the class path for a module
 * of `pom` packaging.
 */
export function javacSkips(entry: string): boolean {
  return (
    existsSync(entry) &&
    statSync(entry).isFile() &&
    !ARCHIVE_NAME.test(path.basename(entry)) &&
    !UNPROBED_NAME.test(path.basename(entry)) &&
    readZipOrFailure(entry).kind !== 'zip'
  );
}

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
  if (javacSkips(entry)) {
    return false;
  }
  const read = readZipOrFailure(entry);
  return read.kind !== 'zip' || read.zip.names.has(name);
}

/** Whether any entry of a processor path declares an annotation processor. */
export function entriesRunProcessors(entries: readonly string[]): boolean {
  return entries.some((entry) => entryHolds(entry, PROCESSOR_SERVICE));
}
