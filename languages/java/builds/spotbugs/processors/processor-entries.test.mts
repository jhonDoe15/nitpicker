import { mkdirSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { readZipOrFailure } from '../../../../../shared/archives/zip-entries.mts';
import { zipOf } from '../../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import {
  archiveLookup,
  entriesRunProcessors,
  entryHolds,
  javacSkips,
} from './processor-entries.mts';

const projectWith = useTempProjects('nitpicker-processor-entries-');

function countingLookup(): {
  readonly holds: (entry: string, name: string) => boolean;
  readonly reads: () => number;
} {
  const read = vi.fn(readZipOrFailure);
  return { holds: archiveLookup(read), reads: () => read.mock.calls.length };
}

const PINNED_TIME = 1_700_000_000;
const SERVICE = 'META-INF/services/javax.annotation.processing.Processor';

describe('processor path entries', () => {
  it('finds a named file in a directory, and never one outside it', () => {
    const root = projectWith({ 'classes/a.txt': '', 'outside.txt': '' });
    const classes = path.join(root, 'classes');

    expect(entryHolds(classes, 'a.txt')).toBe(true);
    expect(entryHolds(classes, 'missing.txt')).toBe(false);
    expect(entryHolds(classes, '../outside.txt')).toBe(false);
    expect(entryHolds(path.join(root, 'absent'), 'a.txt')).toBe(false);
  });

  it('finds a named entry in a jar, and treats a jar it cannot read as holding it', () => {
    const root = projectWith({ 'broken.jar': 'not a zip' });
    const jar = path.join(root, 'tool.jar');
    mkdirSync(path.dirname(jar), { recursive: true });
    writeFileSync(jar, zipOf({ 'a.txt': '' }));

    expect(entryHolds(jar, 'a.txt')).toBe(true);
    expect(entryHolds(jar, 'b.txt')).toBe(false);
    expect(entryHolds(path.join(root, 'broken.jar'), 'a.txt')).toBe(true);
  });

  it('skips a plain file that is not a zip archive, as javac does, but not a broken jar or zip', () => {
    const root = projectWith({
      'pom.xml': '<project/>',
      'broken.jar': 'x',
      'broken.ZIP': 'x',
      'java.base.jmod': 'x',
      'lib/modules': 'x',
    });
    const zipped = path.join(root, 'classes.bin');
    writeFileSync(zipped, zipOf({ [SERVICE]: 'demo.Processor\n' }));
    const pom = path.join(root, 'pom.xml');

    expect(javacSkips(pom)).toBe(true);
    expect(javacSkips(path.join(root, 'broken.jar'))).toBe(false);
    expect(javacSkips(path.join(root, 'broken.ZIP'))).toBe(false);
    expect(javacSkips(zipped)).toBe(false);
    expect(javacSkips(path.join(root, 'java.base.jmod'))).toBe(false);
    expect(javacSkips(path.join(root, 'lib', 'modules'))).toBe(false);
    expect(javacSkips(root)).toBe(false);
    expect(javacSkips(path.join(root, 'absent.xml'))).toBe(false);
    expect(entryHolds(pom, SERVICE)).toBe(false);
    expect(entriesRunProcessors([pom])).toBe(false);
    expect(entriesRunProcessors([pom, zipped])).toBe(true);
  });

  it('runs processors when any entry declares one', () => {
    const root = projectWith({ [`declared/${SERVICE}`]: 'demo.Processor\n', 'empty/a.txt': '' });

    expect(entriesRunProcessors([path.join(root, 'empty')])).toBe(false);
    expect(entriesRunProcessors([path.join(root, 'empty'), path.join(root, 'declared')])).toBe(
      true,
    );
    expect(entriesRunProcessors([])).toBe(false);
  });

  it('reads an unchanged jar once for each name it is asked about', () => {
    const root = projectWith({});
    const lookup = countingLookup();
    const jar = path.join(root, 'once.jar');
    writeFileSync(jar, zipOf({ 'a.txt': '' }));

    expect([lookup.holds(jar, 'a.txt'), lookup.holds(jar, 'a.txt')]).toEqual([true, true]);
    expect(lookup.reads()).toBe(1);
    expect([lookup.holds(jar, 'b.txt'), lookup.holds(jar, 'b.txt')]).toEqual([false, false]);
    expect(lookup.reads()).toBe(2);
  });

  it('reads a jar again once it is rewritten, even at the same size and modification time', () => {
    const root = projectWith({});
    const lookup = countingLookup();
    const jar = path.join(root, 'rewritten.jar');
    const before = zipOf({ 'a.txt': '' });
    const after = zipOf({ 'b.txt': '' });
    writeFileSync(jar, before);
    utimesSync(jar, PINNED_TIME, PINNED_TIME);
    const { mtimeNs } = statSync(jar, { bigint: true });

    expect(lookup.holds(jar, 'a.txt')).toBe(true);
    writeFileSync(jar, after);
    utimesSync(jar, PINNED_TIME, PINNED_TIME);

    expect([after.length, statSync(jar, { bigint: true }).mtimeNs]).toEqual([
      before.length,
      mtimeNs,
    ]);
    expect(lookup.holds(jar, 'a.txt')).toBe(false);
    expect(lookup.reads()).toBe(2);
  });
});
