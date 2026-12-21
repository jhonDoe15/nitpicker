import { existsSync, mkdirSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readZipOrFailure } from '../../../../shared/archives/zip-entries.mts';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { createJarFacts } from './jar-facts.mts';
import { factOrThrow, scanOrThrow } from './jar-scan.mts';
import { sharedDirectory } from './jar-store.mts';
import { entryHolds } from '../spotbugs/processors/processor-entries.mts';
import { CHECKER_SERVICE, IMMUTABLE_CLASS, PROCESSOR_SERVICE } from './jar-scan.mts';

const projectWith = useTempProjects('nitpicker-jar-facts-');
const REWRITTEN_AT = new Date('2030-01-01T00:00:00Z');
const REWRITTEN_AGAIN_AT = new Date('2030-01-02T00:00:00Z');
const MANIFEST = 'META-INF/MANIFEST.MF';

function counting(directory: string | undefined) {
  const open = vi.fn(readZipOrFailure);
  return { facts: createJarFacts({ directory: () => directory, open }), open };
}

function sharedIn(root: string): string {
  const shared = path.join(root, 'build-shared');
  mkdirSync(shared, { recursive: true });
  return shared;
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
      javaModule: { value: false },
      lombokVersion: { value: '1.18.30' },
      lombokVersionExact: { value: '1.18.30' },
      processors: { value: 'lombok.launch.AnnotationProcessorHider$AnnotationProcessor\n' },
      checkers: { value: undefined },
    });
  });

  it('reads the Lombok version off the whole manifest as each caller always did', () => {
    const root = projectWith({});
    const { facts } = counting(undefined);
    const versions = (manifest: string, name: string) => {
      const scan = scanOrThrow(facts.scanOf(writeJar(root, name, { [MANIFEST]: manifest })));
      return [scan.lombokVersion, scan.lombokVersionExact];
    };

    expect(versions('Lombok-Version:\n 1.18.30\n', 'a.jar')).toEqual([
      { value: '1.18.30' },
      { value: '1.18.30' },
    ]);
    expect(versions('Lombok-Version: 1.18.30 extra\r\n', 'b.jar')).toEqual([
      { value: '1.18.30' },
      { value: undefined },
    ]);
    expect(versions('Created-By: x\r\n', 'c.jar')).toEqual([
      { value: undefined },
      { value: undefined },
    ]);
  });

  it('keeps a damaged entry from changing the answers about the others', () => {
    const root = projectWith({});
    const buffer = zipOf({ [MANIFEST]: 'Lombok-Version: 1.18.30\n'.repeat(20), 'a/B.class': '' });
    const at = buffer.indexOf(Buffer.from(MANIFEST)) + MANIFEST.length;
    buffer.fill(0xff, at, at + 6);
    const jar = path.join(root, 'damaged-entry.jar');
    writeFileSync(jar, buffer);
    const { facts } = counting(undefined);
    const scan = scanOrThrow(facts.scanOf(jar));

    expect(scan.holds).toEqual([]);
    expect('failed' in scan.lombokVersionExact).toBe(true);
    expect('failed' in scan.javaModule).toBe(true);
    expect(scan.processors).toEqual({ value: undefined });
    expect(entryHolds(jar, IMMUTABLE_CLASS, facts)).toBe(false);
  });

  it('knows a Java module by its descriptor, its automatic name or a versioned descriptor', () => {
    const root = projectWith({});
    const { facts } = counting(undefined);
    const modular = (files: Record<string, string>, name: string) =>
      scanOrThrow(facts.scanOf(writeJar(root, name, files))).javaModule;

    expect(modular({ 'module-info.class': '' }, 'a.jar')).toEqual({ value: true });
    expect(modular({ [MANIFEST]: 'Automatic-Module-Name: demo.lib\n' }, 'b.jar')).toEqual({
      value: true,
    });
    expect(modular({ 'META-INF/versions/9/module-info.class': '' }, 'c.jar')).toEqual({
      value: true,
    });
    expect(modular({ [CHECKER_SERVICE]: 'demo.Check\n' }, 'd.jar')).toEqual({ value: false });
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
      expect(scanOrThrow(facts.scanOf(jar)).javaModule).toEqual({ value: false });
    }
    expect(open).toHaveBeenCalledTimes(1);
  });

  it('opens each jar once for two modules that share jars, and not again for a second reader of the folder', () => {
    const root = projectWith({});
    const shared = sharedIn(root);
    const jars = ['a.jar', 'b.jar', 'c.jar'].map((name) =>
      writeJar(root, name, { [MANIFEST]: 'Lombok-Version: 1.18.30\n' }),
    );
    const first = counting(shared);
    const second = counting(shared);

    for (const jar of jars) {
      first.facts.scanOf(jar);
    }
    for (const jar of jars) {
      second.facts.scanOf(jar);
    }
    for (const jar of jars) {
      second.facts.digestOf(jar);
    }
    for (const jar of jars) {
      first.facts.digestOf(jar);
    }

    expect(first.open).toHaveBeenCalledTimes(3);
    expect(second.open).not.toHaveBeenCalled();
    expect(second.facts.digestOf(jars[0] ?? '')).toBe(first.facts.digestOf(jars[0] ?? ''));
  });

  it('keeps one small file per jar and fact in the shared folder', () => {
    const root = projectWith({});
    const shared = sharedIn(root);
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
    const shared = sharedIn(root);
    const jar = writeJar(root, 'rewritten.jar', { [IMMUTABLE_CLASS]: '' });
    const { facts, open } = counting(shared);
    const before = facts.digestOf(jar);

    writeFileSync(jar, zipOf({ [IMMUTABLE_CLASS]: '', 'more/Added.class': '' }));
    utimesSync(jar, REWRITTEN_AT, REWRITTEN_AT);

    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(facts.digestOf(jar)).not.toBe(before);
    writeFileSync(jar, zipOf({ [PROCESSOR_SERVICE]: 'demo.P\n' }));
    utimesSync(jar, REWRITTEN_AGAIN_AT, REWRITTEN_AGAIN_AT);
    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([PROCESSOR_SERVICE]);
    expect(open).toHaveBeenCalledTimes(2);
  });

  it('does not keep what it could not read, so the next ask reads again', () => {
    const root = projectWith({});
    const shared = sharedIn(root);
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
    const shared = sharedIn(root);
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

  it('does not bring back a shared folder the run has removed', () => {
    const root = projectWith({});
    const shared = sharedIn(root);
    const jar = writeJar(root, 'late.jar', { [IMMUTABLE_CLASS]: '' });
    const { facts } = counting(shared);
    facts.scanOf(jar);
    rmSync(shared, { recursive: true });

    facts.digestOf(jar);
    writeJar(root, 'later.jar', { [IMMUTABLE_CLASS]: '' });
    facts.scanOf(path.join(root, 'later.jar'));

    expect(existsSync(shared)).toBe(false);
  });

  it('keeps a stored failure as the answer for the facts it covers', () => {
    const root = projectWith({});
    const shared = sharedIn(root);
    const jar = writeJar(root, 'failed.jar', { [IMMUTABLE_CLASS]: '' });
    counting(shared).facts.scanOf(jar);
    const folder = path.join(shared, 'jar-facts-1');
    const file = path.join(folder, readdirSync(folder)[0] ?? '');
    const failed = { failed: 'unreadable entry' };
    writeFileSync(
      file,
      JSON.stringify({
        holds: [],
        javaModule: failed,
        lombokVersion: failed,
        lombokVersionExact: failed,
        processors: failed,
        checkers: failed,
      }),
    );
    const { facts, open } = counting(shared);
    const scan = scanOrThrow(facts.scanOf(jar));

    expect(() => factOrThrow(scan.javaModule)).toThrow('unreadable entry');
    expect(open).not.toHaveBeenCalled();
  });

  const FLAG = { value: false };

  it.each([
    { javaModule: FLAG },
    { holds: 'x', javaModule: FLAG },
    { holds: [], javaModule: FLAG, lombokVersion: { value: 1 } },
  ])('rejects the stored scan %j with a missing or mistyped field', (text) => {
    const root = projectWith({});
    const shared = sharedIn(root);
    const jar = writeJar(root, 'partial.jar', { [IMMUTABLE_CLASS]: '' });
    counting(shared).facts.scanOf(jar);
    const folder = path.join(shared, 'jar-facts-1');
    const file = path.join(folder, readdirSync(folder)[0] ?? '');
    writeFileSync(file, JSON.stringify(text));
    const { facts, open } = counting(shared);

    expect(scanOrThrow(facts.scanOf(jar)).holds).toEqual([IMMUTABLE_CLASS]);
    expect(open).toHaveBeenCalledTimes(1);
  });
});

describe('jar fact readers', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('answers a fact that holds a value and rethrows a failed read', () => {
    expect(factOrThrow({ value: 'ok' })).toBe('ok');
    expect(() => factOrThrow({ failed: 'no manifest' })).toThrow('no manifest');
  });

  it('throws the reason a jar could not be read, whatever its type', () => {
    const reason = new Error('EMFILE');
    expect(() => scanOrThrow({ kind: 'unreadable', error: reason })).toThrow(reason);
    expect(() => scanOrThrow({ kind: 'unreadable', error: 'closed' })).toThrow('closed');
  });

  it('computes the digest of a jar that has no stored key', () => {
    const root = projectWith({});
    const absent = path.join(root, 'absent.jar');
    const { facts } = counting(undefined);

    expect(() => facts.digestOf(absent)).toThrow();
  });

  it('uses the shared build folder only when the environment names one', () => {
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '');
    expect(sharedDirectory()).toBeUndefined();
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '/tmp/shared');
    expect(sharedDirectory()).toBe('/tmp/shared');
  });
});
