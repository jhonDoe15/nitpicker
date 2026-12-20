import { readdirSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { readZipOrFailure } from '../../../../shared/archives/zip-entries.mts';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { createJarFacts, scanOrThrow } from './jar-facts.mts';
import { CHECKER_SERVICE, IMMUTABLE_CLASS, PROCESSOR_SERVICE } from './jar-scan.mts';

const projectWith = useTempProjects('nitpicker-jar-facts-');
const MANIFEST = 'META-INF/MANIFEST.MF';

function counting(directory: string | undefined) {
  const open = vi.fn(readZipOrFailure);
  return { facts: createJarFacts({ directory: () => directory, open }), open };
}

function writeJar(root: string, name: string, files: Record<string, string>): string {
  const jar = path.join(root, name);
  writeFileSync(jar, zipOf(files));
  return jar;
}

describe('jar scans', () => {
  it('keeps the facts the steps ask about and nothing else of the jar', () => {
    const root = projectWith({});
    const jar = writeJar(root, 'lombok.jar', {
      [MANIFEST]: 'Manifest-Version: 1.0\nCreated-By: x\nLombok-Version: 1.18.30\n',
      [PROCESSOR_SERVICE]: 'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
      [IMMUTABLE_CLASS]: '',
      'big/Other.class': 'x'.repeat(1000),
    });
    const { facts } = counting(undefined);

    expect(scanOrThrow(facts.scanOf(jar))).toEqual({
      holds: [PROCESSOR_SERVICE, IMMUTABLE_CLASS],
      javaModule: false,
      manifest: 'Lombok-Version: 1.18.30',
      processors: 'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n',
      checkers: undefined,
    });
  });

  it('knows a Java module by its descriptor, its automatic name or a versioned descriptor', () => {
    const root = projectWith({});
    const { facts } = counting(undefined);
    const modular = (files: Record<string, string>, name: string) =>
      scanOrThrow(facts.scanOf(writeJar(root, name, files))).javaModule;

    expect(modular({ 'module-info.class': '' }, 'a.jar')).toBe(true);
    expect(modular({ [MANIFEST]: 'Automatic-Module-Name: demo.lib\n' }, 'b.jar')).toBe(true);
    expect(modular({ 'META-INF/versions/9/module-info.class': '' }, 'c.jar')).toBe(true);
    expect(modular({ [CHECKER_SERVICE]: 'demo.Check\n' }, 'd.jar')).toBe(false);
  });

  it('reports a file that is not an archive as unreadable', () => {
    const root = projectWith({ 'broken.jar': 'not a zip' });
    const { facts } = counting(undefined);

    expect(facts.scanOf(path.join(root, 'broken.jar')).kind).toBe('unreadable');
    expect(facts.scanOf(path.join(root, 'absent.jar')).kind).toBe('unreadable');
  });
});

describe('reading a jar once per build', () => {
  it('opens a jar once however many steps and source sets ask about it', () => {
    const root = projectWith({});
    const jar = writeJar(root, 'shared.jar', { [PROCESSOR_SERVICE]: 'demo.P\n' });
    const { facts, open } = counting(undefined);

    for (const repeat of Array.from({ length: 3 })) {
      expect(repeat).toBeUndefined();
      expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([PROCESSOR_SERVICE]);
      expect(scanOrThrow(facts.scanOf(jar)).javaModule).toBe(false);
    }
    expect(open).toHaveBeenCalledTimes(1);
  });

  it('opens each jar once for two modules that share jars, in separate processes too', () => {
    const root = projectWith({});
    const shared = path.join(root, 'build-shared');
    const jars = ['a.jar', 'b.jar', 'c.jar'].map((name) =>
      writeJar(root, name, { [MANIFEST]: 'Lombok-Version: 1.18.30\n' }),
    );
    const first = counting(shared);
    const second = counting(shared);

    jars.forEach((jar) => first.facts.scanOf(jar));
    jars.forEach((jar) => second.facts.scanOf(jar));
    jars.forEach((jar) => second.facts.digestOf(jar));
    jars.forEach((jar) => first.facts.digestOf(jar));

    expect(first.open).toHaveBeenCalledTimes(3);
    expect(second.open).not.toHaveBeenCalled();
    expect(second.facts.digestOf(jars[0] ?? '')).toBe(first.facts.digestOf(jars[0] ?? ''));
  });

  it('keeps one small file per jar and fact in the shared folder', () => {
    const root = projectWith({});
    const shared = path.join(root, 'build-shared');
    const jar = writeJar(root, 'one.jar', { [IMMUTABLE_CLASS]: '' });
    const { facts } = counting(shared);

    facts.scanOf(jar);
    facts.digestOf(jar);

    const stored = readdirSync(path.join(shared, 'jar-facts-1')).sort();
    expect(stored.map((file) => file.replace(/^[0-9a-f]{64}/u, ''))).toEqual([
      '.digest',
      '.scan.json',
    ]);
    expect(stored.every((file) => !file.endsWith('.tmp'))).toBe(true);
  });

  it('reads a jar again when it was rewritten', () => {
    const root = projectWith({});
    const shared = path.join(root, 'build-shared');
    const jar = writeJar(root, 'rewritten.jar', { [IMMUTABLE_CLASS]: '' });
    const { facts, open } = counting(shared);
    const before = facts.digestOf(jar);

    writeFileSync(jar, zipOf({ [IMMUTABLE_CLASS]: '', 'more/Added.class': '' }));
    utimesSync(jar, new Date(), new Date(Date.now() + 5000));

    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(facts.digestOf(jar)).not.toBe(before);
    writeFileSync(jar, zipOf({ [PROCESSOR_SERVICE]: 'demo.P\n' }));
    utimesSync(jar, new Date(), new Date(Date.now() + 9000));
    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([PROCESSOR_SERVICE]);
    expect(open).toHaveBeenCalledTimes(2);
  });

  it('does not keep what it could not read, so the next ask reads again', () => {
    const root = projectWith({});
    const shared = path.join(root, 'build-shared');
    const jar = writeJar(root, 'busy.jar', { [IMMUTABLE_CLASS]: '' });
    const open = vi
      .fn(readZipOrFailure)
      .mockReturnValueOnce({ kind: 'unreadable', error: new Error('EMFILE') });
    const facts = createJarFacts({ directory: () => shared, open });

    expect(facts.scanOf(jar).kind).toBe('unreadable');
    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(open).toHaveBeenCalledTimes(2);
  });

  it('reads the jar when a stored file is damaged or from another layout', () => {
    const root = projectWith({});
    const shared = path.join(root, 'build-shared');
    const jar = writeJar(root, 'damaged.jar', { [IMMUTABLE_CLASS]: '' });
    counting(shared).facts.scanOf(jar);
    counting(shared).facts.digestOf(jar);
    const folder = path.join(shared, 'jar-facts-1');
    for (const file of readdirSync(folder)) {
      writeFileSync(path.join(folder, file), file.endsWith('.json') ? '{"holds":["x"]}' : 'short');
    }
    const { facts, open } = counting(shared);

    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(facts.digestOf(jar)).toMatch(/^[0-9a-f]{64}$/u);
    expect(open).toHaveBeenCalledTimes(1);
  });

  it('works without a shared folder, and when the folder cannot be written', () => {
    const root = projectWith({ 'not-a-folder': 'x' });
    const jar = writeJar(root, 'plain.jar', { [IMMUTABLE_CLASS]: '' });
    const blocked = counting(path.join(root, 'not-a-folder'));

    expect(scanOrThrow(blocked.facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(scanOrThrow(blocked.facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(blocked.open).toHaveBeenCalledTimes(1);
  });
});
