import { readdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { TransientBuildError } from './build-once.mts';
import { buildOnceAsync } from './build-once-async.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';

const { temporaryRoot } = useGitFixtures();

describe('buildOnceAsync', () => {
  it('builds on every call when no shared directory is configured', async () => {
    const build = vi.fn(() => Promise.resolve('graph'));

    expect(await buildOnceAsync('key', build, { directory: undefined })).toBe('graph');
    expect(await buildOnceAsync('key', build, { directory: '' })).toBe('graph');
    expect(build).toHaveBeenCalledTimes(2);
  });

  it('builds once for callers that wait at the same time and leaves no lock', async () => {
    const directory = temporaryRoot('nitpicker-build-once-async-');
    const build = vi.fn(
      () =>
        new Promise<string>((resolve) => {
          setTimeout(() => {
            resolve('graph');
          }, 50);
        }),
    );

    const texts = await Promise.all([
      buildOnceAsync('key', build, { directory }),
      buildOnceAsync('key', build, { directory }),
    ]);

    expect(texts).toEqual(['graph', 'graph']);
    expect(build).toHaveBeenCalledTimes(1);
    expect(readdirSync(directory)).toEqual(['key.result']);
  });

  it('records a failure for later callers but not a transient one', async () => {
    const directory = temporaryRoot('nitpicker-build-once-async-');

    await expect(
      buildOnceAsync('lost', () => Promise.reject(new TransientBuildError('killed')), {
        directory,
      }),
    ).rejects.toThrow('killed');
    await expect(
      buildOnceAsync('broken', () => Promise.reject(new Error('bad graph')), { directory }),
    ).rejects.toThrow('bad graph');
    const later = vi.fn(() => Promise.resolve('graph'));

    expect(await buildOnceAsync('lost', later, { directory })).toBe('graph');
    await expect(buildOnceAsync('broken', later, { directory })).rejects.toThrow('bad graph');
    expect(later).toHaveBeenCalledTimes(1);
  });

  it('waits for the build another process holds the lock for', async () => {
    const directory = temporaryRoot('nitpicker-build-once-async-');
    writeFileSync(path.join(directory, 'key.lock'), String(process.pid));
    const build = vi.fn(() => Promise.resolve('own'));
    const pause = vi.fn((milliseconds: number) => {
      writeFileSync(path.join(directory, 'key.result'), 'theirs');
      return Promise.resolve(milliseconds);
    });

    expect(await buildOnceAsync('key', build, { directory, pause })).toBe('theirs');
    expect(build).not.toHaveBeenCalled();
    expect(pause).toHaveBeenCalledWith(25);
  });
});
