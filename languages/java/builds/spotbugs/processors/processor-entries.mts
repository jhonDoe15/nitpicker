import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { jarFacts, type JarFacts, type ProbedName } from '../../jar-facts/jar-facts.mts';
import { PROCESSOR_SERVICE } from '../../jar-facts/jar-scan.mts';
import { resolveInside } from '../../../../../shared/conventions/read-inside.mts';

const ARCHIVE_NAME = /\.(?:jar|zip)$/iu;
const UNPROBED_NAME = /(?:\.jmod|^modules)$/u;

/**
 * Whether javac leaves the path entry out: a plain file whose name does not end in `.jar`, `.zip` or `.jmod`, is not
 * named `modules`, and does not open as a zip archive, such as the `pom.xml` Maven puts on the class path for a module
 * of `pom` packaging.
 */
export function javacSkips(entry: string, facts: JarFacts = jarFacts): boolean {
  return (
    existsSync(entry) &&
    statSync(entry).isFile() &&
    !ARCHIVE_NAME.test(path.basename(entry)) &&
    !UNPROBED_NAME.test(path.basename(entry)) &&
    facts.scanOf(entry).kind !== 'scan'
  );
}

/** Whether a path entry holds a named file: a file under a directory, or an entry of an archive. */
export type EntryHolds = (entry: string, name: ProbedName) => boolean;

/**
 * Whether a path entry holds a named file. A jar is read once for the whole build, whatever asks; a jar it could not
 * read counts as holding the name and is read again next time, so a passing error such as too many open files costs
 * only that answer.
 */
export function entryHolds(entry: string, name: ProbedName, facts: JarFacts = jarFacts): boolean {
  if (!existsSync(entry)) {
    return false;
  }
  if (statSync(entry).isDirectory()) {
    const full = resolveInside(entry, name);
    return full !== undefined && existsSync(full);
  }
  if (javacSkips(entry, facts)) {
    return false;
  }
  const read = facts.scanOf(entry);
  return read.kind !== 'scan' || read.scan.holds.includes(name);
}

/** Whether any entry of a processor path declares an annotation processor. */
export function entriesRunProcessors(entries: readonly string[]): boolean {
  return entries.some((entry) => entryHolds(entry, PROCESSOR_SERVICE));
}
