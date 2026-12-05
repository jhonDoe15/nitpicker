import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { zipOf } from '../../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { entriesRunProcessors, entryHolds } from './processor-entries.mts';

const projectWith = useTempProjects('nitpicker-processor-entries-');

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

  it('runs processors when any entry declares one', () => {
    const root = projectWith({ [`declared/${SERVICE}`]: 'demo.Processor\n', 'empty/a.txt': '' });

    expect(entriesRunProcessors([path.join(root, 'empty')])).toBe(false);
    expect(entriesRunProcessors([path.join(root, 'empty'), path.join(root, 'declared')])).toBe(
      true,
    );
    expect(entriesRunProcessors([])).toBe(false);
  });
});
