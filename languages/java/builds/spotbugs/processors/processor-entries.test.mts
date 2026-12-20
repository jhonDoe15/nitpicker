import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { IMMUTABLE_CLASS } from '../../jar-facts/jar-scan.mts';
import { entriesRunProcessors, entryHolds, javacSkips } from './processor-entries.mts';

const projectWith = useTempProjects('nitpicker-processor-entries-');

const SERVICE = 'META-INF/services/javax.annotation.processing.Processor';

describe('processor path entries', () => {
  it('finds a named file in a directory, and never one outside it', () => {
    const root = projectWith({ [`classes/${IMMUTABLE_CLASS}`]: '', 'outside.txt': '' });
    const classes = path.join(root, 'classes');

    expect(entryHolds(classes, IMMUTABLE_CLASS)).toBe(true);
    expect(entryHolds(classes, SERVICE)).toBe(false);
    expect(entryHolds(classes, '../outside.txt' as never)).toBe(false);
    expect(entryHolds(path.join(root, 'absent'), IMMUTABLE_CLASS)).toBe(false);
  });

  it('finds a named entry in a jar, and treats a jar it cannot read as holding it', () => {
    const root = projectWith({ 'broken.jar': 'not a zip' });
    const jar = path.join(root, 'tool.jar');
    mkdirSync(path.dirname(jar), { recursive: true });
    writeFileSync(jar, zipOf({ [IMMUTABLE_CLASS]: '' }));

    expect(entryHolds(jar, IMMUTABLE_CLASS)).toBe(true);
    expect(entryHolds(jar, SERVICE)).toBe(false);
    expect(entryHolds(path.join(root, 'broken.jar'), IMMUTABLE_CLASS)).toBe(true);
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
});
