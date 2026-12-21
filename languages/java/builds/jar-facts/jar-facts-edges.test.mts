import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../core/tooling/build-once/build-once.mts';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { createJarFacts, factOrThrow, jarFacts, scanOrThrow } from './jar-facts.mts';
import { jarKey, sharedDirectory } from './jar-store.mts';

const projectWith = useTempProjects('nitpicker-jar-facts-edges-');
const MANIFEST = 'META-INF/MANIFEST.MF';
const IMMUTABLE = 'com/google/errorprone/annotations/Immutable.class';

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('shared build folder of the run', () => {
  it('is the folder named by the environment, and none when it is unset or empty', () => {
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '/shared/run');
    expect(sharedDirectory()).toBe('/shared/run');
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, '');
    expect(sharedDirectory()).toBeUndefined();
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, undefined);
    expect(sharedDirectory()).toBeUndefined();
    vi.unstubAllEnvs();
  });

  it('is used by the default facts of the process', () => {
    const root = projectWith({});
    const shared = path.join(root, 'shared');
    mkdirSync(shared);
    const jar = path.join(root, 'one.jar');
    writeFileSync(jar, zipOf({ [IMMUTABLE]: '' }));
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, shared);
    jarFacts.scanOf(jar);
    expect(readdirSync(path.join(shared, 'jar-facts-1'))).toHaveLength(1);
  });
});

describe('digests and facts that failed', () => {
  it('remembers the digest of a jar and fails for a jar that is gone', () => {
    const root = projectWith({});
    const jar = path.join(root, 'one.jar');
    writeFileSync(jar, zipOf({ [IMMUTABLE]: '' }));
    const facts = createJarFacts({ directory: () => undefined });

    expect(facts.digestOf(jar)).toBe(facts.digestOf(jar));
    expect(() => facts.digestOf(path.join(root, 'gone.jar'))).toThrow('ENOENT');
    expect(jarKey(path.join(root, 'gone.jar'))).toBeUndefined();
  });

  it('digests a file that is not an archive by its whole content', () => {
    const root = projectWith({ 'plain.jar': 'plain text' });
    const facts = createJarFacts({ directory: () => undefined });
    expect(facts.digestOf(path.join(root, 'plain.jar'))).toMatch(/^[0-9a-f]{64}$/u);
  });

  it('throws what a failed fact or an unreadable jar failed with', () => {
    expect(factOrThrow({ value: 3 })).toBe(3);
    expect(() => factOrThrow({ failed: 'damaged entry' })).toThrow('damaged entry');
    expect(() => scanOrThrow({ kind: 'unreadable', error: 'no handle' })).toThrow('no handle');
    const error = new Error('busy');
    expect(() => scanOrThrow({ kind: 'unreadable', error })).toThrow(error);
  });

  it('keeps a failed fact in the shared folder for the next reader', () => {
    const root = projectWith({});
    const shared = path.join(root, 'shared');
    mkdirSync(shared);
    const buffer = zipOf({ [MANIFEST]: 'Lombok-Version: 1.18.30\n'.repeat(20), 'a/B.class': '' });
    const at = buffer.indexOf(Buffer.from(MANIFEST)) + MANIFEST.length;
    buffer.fill(0xff, at, at + 6);
    const jar = path.join(root, 'damaged.jar');
    writeFileSync(jar, buffer);
    const first = createJarFacts({ directory: () => shared });
    const second = createJarFacts({ directory: () => shared });

    const written = scanOrThrow(first.scanOf(jar));
    expect('failed' in written.lombokVersion).toBe(true);
    expect(scanOrThrow(second.scanOf(jar))).toEqual(written);
  });
});
