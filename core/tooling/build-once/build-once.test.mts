import { existsSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  buildOnce,
  SHARED_BUILD_DIRECTORY_ENVIRONMENT,
  TransientBuildError,
  withSharedBuildDirectory,
} from './build-once.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { removeTrackedTemporaryPaths } from '../temporary-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';

const ABSENT_PROCESS_ID = 2_147_483_646;
const { temporaryRoot } = useGitFixtures();

afterEach(() => {
  vi.unstubAllEnvs();
});

function sharedDirectory() {
  return temporaryRoot('nitpicker-build-once-');
}

function countingBuild(text: string) {
  const build = vi.fn(() => text);
  return build;
}

describe('buildOnce', () => {
  it('builds on every call when no shared directory is configured', () => {
    const build = countingBuild('graph');

    expect(buildOnce('key', build, { directory: undefined })).toBe('graph');
    expect(buildOnce('key', build, { directory: '' })).toBe('graph');

    expect(build).toHaveBeenCalledTimes(2);
  });

  it('builds on the first call and reuses the result afterwards', () => {
    const directory = sharedDirectory();
    const build = countingBuild('graph');

    expect(buildOnce('key', build, { directory })).toBe('graph');
    expect(buildOnce('key', build, { directory })).toBe('graph');

    expect(build).toHaveBeenCalledTimes(1);
    expect(existsSync(path.join(directory, 'key.lock'))).toBe(false);
  });

  it('reads the directory from the environment', () => {
    const directory = sharedDirectory();
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, directory);
    const build = countingBuild('graph');

    buildOnce('key', build);
    buildOnce('key', build);

    expect(build).toHaveBeenCalledTimes(1);
    expect(readdirSync(directory)).toEqual(['key.result']);
  });

  it('keeps results for different keys apart', () => {
    const directory = sharedDirectory();

    expect(buildOnce('first', () => 'one', { directory })).toBe('one');
    expect(buildOnce('second', () => 'two', { directory })).toBe('two');
  });

  it('waits for a running builder and reuses its result', () => {
    const directory = sharedDirectory();
    writeFileSync(path.join(directory, 'key.lock'), String(process.pid));
    const build = countingBuild('own');
    const pause = vi.fn(() => {
      writeFileSync(path.join(directory, 'key.result'), 'from the other builder');
      rmSync(path.join(directory, 'key.lock'));
    });

    expect(buildOnce('key', build, { directory, pause })).toBe('from the other builder');

    expect(pause).toHaveBeenCalledTimes(1);
    expect(build).not.toHaveBeenCalled();
  });

  it('keeps waiting while the lock owner is alive and has produced nothing', () => {
    const directory = sharedDirectory();
    writeFileSync(path.join(directory, 'key.lock'), String(process.pid));
    const pause = vi.fn();
    pause
      .mockImplementationOnce(() => {})
      .mockImplementationOnce(() => {
        writeFileSync(path.join(directory, 'key.result'), 'late');
      });

    expect(buildOnce('key', countingBuild('own'), { directory, pause })).toBe('late');

    expect(pause).toHaveBeenCalledTimes(2);
  });

  it('gives up when a live builder never finishes', () => {
    const directory = sharedDirectory();
    writeFileSync(path.join(directory, 'key.lock'), String(process.pid));
    const build = countingBuild('own');

    expect(() => buildOnce('key', build, { directory, pause: vi.fn() })).toThrow(
      'Timed out waiting for the shared build',
    );

    expect(build).not.toHaveBeenCalled();
  });

  it('takes over a lock whose owner has died', () => {
    const directory = sharedDirectory();
    writeFileSync(path.join(directory, 'key.lock'), String(ABSENT_PROCESS_ID));
    const build = countingBuild('own');

    expect(buildOnce('key', build, { directory, pause: vi.fn() })).toBe('own');

    expect(build).toHaveBeenCalledTimes(1);
  });

  it('leaves no claimed lock behind after taking over', () => {
    const directory = sharedDirectory();
    writeFileSync(path.join(directory, 'key.lock'), String(ABSENT_PROCESS_ID));
    let during;

    buildOnce(
      'key',
      () => {
        during = readdirSync(directory).sort();
        return 'own';
      },
      { directory },
    );

    expect(during).toEqual(['key.lock']);
    expect(readdirSync(directory)).toEqual(['key.result']);
  });

  it('takes over an empty lock once it is old enough to be a crash leftover', () => {
    const directory = sharedDirectory();
    const lock = path.join(directory, 'key.lock');
    writeFileSync(lock, '');
    const old = new Date(Date.UTC(2000, 0, 1));
    utimesSync(lock, old, old);
    const build = countingBuild('own');

    expect(buildOnce('key', build, { directory, pause: vi.fn() })).toBe('own');

    expect(build).toHaveBeenCalledTimes(1);
  });

  it('waits for a fresh empty lock, which may still be about to receive its owner', () => {
    const directory = sharedDirectory();
    writeFileSync(path.join(directory, 'key.lock'), '');
    const build = countingBuild('own');

    expect(() => buildOnce('key', build, { directory, pause: vi.fn() })).toThrow(
      'Timed out waiting for the shared build',
    );

    expect(build).not.toHaveBeenCalled();
    expect(readFileSync(path.join(directory, 'key.lock'), 'utf8')).toBe('');
  });

  it('does not record an interrupted build, so the next caller builds', () => {
    const directory = sharedDirectory();
    const interrupted = vi.fn(() => {
      throw new TransientBuildError('terminated by SIGTERM');
    });
    const next = countingBuild('own');

    expect(() => buildOnce('key', interrupted, { directory })).toThrow('terminated by SIGTERM');
    expect(readdirSync(directory)).toEqual([]);

    expect(buildOnce('key', next, { directory })).toBe('own');
    expect(next).toHaveBeenCalledTimes(1);
  });

  it('shares a failed build instead of building again', () => {
    const directory = sharedDirectory();
    const failing = vi.fn(() => {
      throw new Error('cruise failed');
    });
    const other = countingBuild('own');

    expect(() => buildOnce('key', failing, { directory })).toThrow('cruise failed');
    expect(() => buildOnce('key', other, { directory })).toThrow('cruise failed');

    expect(failing).toHaveBeenCalledTimes(1);
    expect(other).not.toHaveBeenCalled();
    expect(existsSync(path.join(directory, 'key.lock'))).toBe(false);
  });
});

describe('a failure that is not an error object', () => {
  it('is shared as its text', () => {
    const directory = sharedDirectory();
    const other = countingBuild('own');
    const failure: unknown = 'plain failure';
    const plain = vi.fn(() => {
      throw failure;
    });

    expect(() => buildOnce('plain', plain, { directory })).toThrow('plain failure');
    expect(() => buildOnce('plain', other, { directory })).toThrow('plain failure');
    expect(readFileSync(path.join(directory, 'plain.failure'), 'utf8')).toBe('plain failure');
    expect(other).not.toHaveBeenCalled();
  });
});

describe('withSharedBuildDirectory', () => {
  it('hands the operation a directory that exists until it settles', async () => {
    let directory = '';

    const result = await withSharedBuildDirectory(async (environment) => {
      directory = textOf(environment[SHARED_BUILD_DIRECTORY_ENVIRONMENT]);
      await Promise.resolve();
      expect(existsSync(directory)).toBe(true);
      return 'done';
    });

    expect(result).toBe('done');
    expect(existsSync(directory)).toBe(false);
  });

  it('removes the directory through the temporary path registry if the process is interrupted', async () => {
    let directory = '';

    await withSharedBuildDirectory((environment) => {
      directory = textOf(environment[SHARED_BUILD_DIRECTORY_ENVIRONMENT]);
      removeTrackedTemporaryPaths();
      expect(existsSync(directory)).toBe(false);
      return Promise.resolve();
    });
  });

  it('removes the directory when the operation rejects', async () => {
    let directory = '';

    await expect(
      withSharedBuildDirectory((environment) => {
        directory = textOf(environment[SHARED_BUILD_DIRECTORY_ENVIRONMENT]);
        writeFileSync(path.join(directory, 'key.result'), 'graph');
        return Promise.reject(new Error('scheduler crashed'));
      }),
    ).rejects.toThrow('scheduler crashed');

    expect(existsSync(directory)).toBe(false);
  });
});
