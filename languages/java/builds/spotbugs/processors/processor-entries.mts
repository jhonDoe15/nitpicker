import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { type ZipRead, readZipOrFailure } from '../../../../../shared/archives/zip-entries.mts';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';
import { factHolds, jarFacts } from '../../jar-facts/jar-facts.mts';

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

/** Whether a path entry holds a named file: a file under a directory, or an entry of an archive. */
export type EntryHolds = (entry: string, name: string) => boolean;

/** Reads an archive file for `archiveLookup`; the default is the whole-directory zip read. */
export type ArchiveRead = (file: string) => ZipRead;

function buildHolds(entry: string, name: string): boolean | undefined {
  const facts = jarFacts(entry);
  return facts === undefined ? undefined : factHolds(facts, name);
}

/**
 * The check whether a path entry holds a named file, for one run over a project's source sets, which share most class
 * path jars. It keeps each jar's entry names, so a jar is read once for all names, and never checks whether a jar
 * changed: the caller makes one per run, while the class path is fixed. A jar it could not read counts as holding the
 * name and is read again next time, so a passing error such as too many open files costs only that answer. With the
 * default read, a name the build's `jarFacts` record is answered from them, so other processes and modules share it.
 */
export function archiveLookup(read: ArchiveRead = readZipOrFailure): EntryHolds {
  const names = new Map<string, ReadonlySet<string>>();
  return (entry, name) => {
    const known = names.get(path.resolve(entry));
    if (known !== undefined) {
      return known.has(name);
    }
    if (!existsSync(entry)) {
      return false;
    }
    if (statSync(entry).isDirectory()) {
      const full = resolveInside(entry, name);
      return full !== undefined && existsSync(full);
    }
    if (javacSkips(entry)) {
      return false;
    }
    const recorded = read === readZipOrFailure ? buildHolds(entry, name) : undefined;
    if (recorded !== undefined) {
      return recorded;
    }
    const zip = read(entry);
    if (zip.kind !== 'zip') {
      return true;
    }
    names.set(path.resolve(entry), zip.zip.names);
    return zip.zip.names.has(name);
  };
}

/** Whether a path entry holds a named file, read fresh on every call; a run over many sets uses `archiveLookup`. */
export function entryHolds(entry: string, name: string): boolean {
  return archiveLookup()(entry, name);
}

/** Whether any entry of a processor path declares an annotation processor. */
export function entriesRunProcessors(entries: readonly string[]): boolean {
  return entries.some((entry) => entryHolds(entry, PROCESSOR_SERVICE));
}
