import { type BigIntStats, existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { type ZipRead, readZipOrFailure } from '../../../../../shared/archives/zip-entries.mts';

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

function stampOf({ dev, ino, size, mtimeNs, ctimeNs }: BigIntStats): string {
  return [dev, ino, size, mtimeNs, ctimeNs].join(':');
}

function archiveHolds(read: ArchiveRead, entry: string, name: string): boolean {
  if (javacSkips(entry)) {
    return false;
  }
  const zip = read(entry);
  return zip.kind !== 'zip' || zip.zip.names.has(name);
}

type Answer = { readonly stamp: string; readonly holds: boolean };
type Remembered = {
  readonly read: ArchiveRead;
  readonly answers: Map<string, Map<string, Answer>>;
};

function rememberedHolds(
  { read, answers }: Remembered,
  { entry, name }: { entry: string; name: string },
  stats: BigIntStats,
): boolean {
  const stamp = stampOf(stats);
  const byName = answers.get(path.resolve(entry)) ?? new Map<string, Answer>();
  answers.set(path.resolve(entry), byName);
  const known = byName.get(name);
  const holds = known?.stamp === stamp ? known.holds : archiveHolds(read, entry, name);
  byName.set(name, { stamp, holds });
  return holds;
}

/** Reads an archive file for `archiveLookup`; the default is the whole-directory zip read. */
export type ArchiveRead = (file: string) => ZipRead;

/**
 * Builds the check whether a path entry holds a named file. Every source set asks the same names of mostly the same
 * class path jars, and reading a jar's whole directory costs milliseconds, so the check keeps each archive's answer
 * while the file keeps its device, inode, size, modification and change times; a jar rewritten or replaced in between
 * is read again. Directories are looked at on every call.
 */
export function archiveLookup(
  read: ArchiveRead = readZipOrFailure,
): (entry: string, name: string) => boolean {
  const remembered: Remembered = { read, answers: new Map() };
  return (entry, name) => {
    if (!existsSync(entry)) {
      return false;
    }
    const stats = statSync(entry, { bigint: true });
    if (stats.isDirectory()) {
      const base = path.resolve(entry);
      const full = path.resolve(base, name);
      if (!full.startsWith(base + path.sep)) {
        return false;
      }
      return existsSync(full);
    }
    return rememberedHolds(remembered, { entry, name }, stats);
  };
}

export const entryHolds = archiveLookup();

/** Whether any entry of a processor path declares an annotation processor. */
export function entriesRunProcessors(entries: readonly string[]): boolean {
  return entries.some((entry) => entryHolds(entry, PROCESSOR_SERVICE));
}
