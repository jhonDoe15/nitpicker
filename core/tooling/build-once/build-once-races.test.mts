import {
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';

const hooks = vi.hoisted(() => ({
  beforeRename: () => {},
  beforeLockCreate: () => {},
  beforeLink: () => {},
  beforeStat: () => {},
}));

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:fs')>();
  return {
    ...actual,
    linkSync(from: string, to: string) {
      hooks.beforeLink();
      actual.linkSync(from, to);
    },
    statSync(file: string) {
      hooks.beforeStat();
      return actual.statSync(file);
    },
    renameSync(from: string, to: string) {
      if (from.endsWith('.lock')) {
        hooks.beforeRename();
      }
      actual.renameSync(from, to);
    },
    writeFileSync(file: string, data: string, options?: { flag?: string }) {
      if (file.endsWith('.lock') && options?.flag === 'wx') {
        hooks.beforeLockCreate();
      }
      actual.writeFileSync(file, data, options);
    },
  };
});

const { buildOnce } = await import('./build-once.mts');
const { buildOnceAsync } = await import('./build-once-async.mts');

const ABSENT_PROCESS_ID = 2_147_483_646;
const { temporaryRoot } = useGitFixtures();

afterEach(() => {
  hooks.beforeRename = () => {};
  hooks.beforeLockCreate = () => {};
  hooks.beforeLink = () => {};
  hooks.beforeStat = () => {};
});

function sharedDirectory() {
  return temporaryRoot('nitpicker-build-once-races-');
}

const TIMED_OUT = 'Timed out waiting for the shared build';
const OLD = new Date(Date.UTC(2000, 0, 1));

function lockedBy(owner: string) {
  const directory = sharedDirectory();
  const lock = path.join(directory, 'key.lock');
  writeFileSync(lock, owner);
  return { directory, lock };
}

function waitFor(directory: string) {
  return () => buildOnce('key', () => 'own', { directory, pause: () => {} });
}

function replacedByLiveOwner(lock: string) {
  hooks.beforeRename = () => {
    hooks.beforeRename = () => {};
    writeFileSync(lock, String(process.pid));
  };
}

describe('buildOnce when the lock cannot be handled', () => {
  it('reports a shared directory that does not exist', () => {
    const directory = path.join(sharedDirectory(), 'gone');

    expect(waitFor(directory)).toThrow('ENOENT');
  });

  it('reports a result it cannot read', () => {
    const directory = sharedDirectory();
    mkdirSync(path.join(directory, 'key.result'));

    expect(waitFor(directory)).toThrow('EISDIR');
  });

  it('keeps waiting on a lock that names no process', () => {
    const { directory } = lockedBy('not a process');

    expect(waitFor(directory)).toThrow(TIMED_OUT);
  });

  it('keeps waiting on a lock that leads nowhere', () => {
    const directory = sharedDirectory();
    symlinkSync(path.join(directory, 'gone'), path.join(directory, 'key.lock'));

    expect(waitFor(directory)).toThrow(TIMED_OUT);
  });

  it('builds when another caller removed the stale lock first', () => {
    const { directory, lock } = lockedBy(String(ABSENT_PROCESS_ID));
    hooks.beforeRename = () => {
      hooks.beforeRename = () => {};
      rmSync(lock);
    };

    expect(waitFor(directory)()).toBe('own');
  });

  it('reports a stale lock it cannot claim', () => {
    const { directory, lock } = lockedBy(String(ABSENT_PROCESS_ID));
    mkdirSync(`${lock}.${String(process.pid)}.stale`);

    expect(waitFor(directory)).toThrow('EISDIR');
  });

  it('leaves a newer lock in place when it cannot put the claimed one back', () => {
    const { directory, lock } = lockedBy(String(ABSENT_PROCESS_ID));
    replacedByLiveOwner(lock);
    hooks.beforeLink = () => {
      writeFileSync(lock, String(process.pid));
    };

    expect(waitFor(directory)).toThrow(TIMED_OUT);
    expect(readdirSync(directory)).toEqual(['key.lock']);
  });

  it('reports a claimed lock it cannot put back', () => {
    const { directory, lock } = lockedBy(String(ABSENT_PROCESS_ID));
    replacedByLiveOwner(lock);
    hooks.beforeLink = () => {
      rmSync(`${lock}.${String(process.pid)}.stale`);
    };

    expect(waitFor(directory)).toThrow('ENOENT');
  });

  it('takes an empty lock that vanished while it was aged as a fresh one', () => {
    const { directory, lock } = lockedBy('');
    utimesSync(lock, OLD, OLD);
    hooks.beforeStat = () => {
      hooks.beforeStat = () => {};
      rmSync(lock);
    };

    expect(waitFor(directory)()).toBe('own');
  });

  it('reports an empty lock it cannot age', () => {
    const { directory } = lockedBy('');
    hooks.beforeStat = () => {
      rmSync(directory, { recursive: true });
      writeFileSync(directory, '');
    };

    expect(waitFor(directory)).toThrow('ENOTDIR');
  });
});

describe('buildOnce races', () => {
  it('keeps a live lock that replaced the stale one while this caller was deciding', () => {
    const directory = sharedDirectory();
    const lock = path.join(directory, 'key.lock');
    writeFileSync(lock, String(ABSENT_PROCESS_ID));
    hooks.beforeRename = () => {
      hooks.beforeRename = () => {};
      writeFileSync(lock, String(process.pid));
    };
    const build = vi.fn(() => 'own');

    expect(() => buildOnce('key', build, { directory, pause: vi.fn() })).toThrow(
      'Timed out waiting for the shared build',
    );

    expect(build).not.toHaveBeenCalled();
    expect(readdirSync(directory)).toEqual(['key.lock']);
    expect(readFileSync(lock, 'utf8')).toBe(String(process.pid));
  });

  it('returns the result another builder finished before this caller got the lock', () => {
    const directory = sharedDirectory();
    hooks.beforeLockCreate = () => {
      hooks.beforeLockCreate = () => {};
      writeFileSync(path.join(directory, 'key.result'), 'from the other builder');
    };
    const build = vi.fn(() => 'own');

    expect(buildOnce('key', build, { directory })).toBe('from the other builder');

    expect(build).not.toHaveBeenCalled();
    expect(readdirSync(directory)).toEqual(['key.result']);
  });

  it('returns the result another builder finished before this async caller got the lock', async () => {
    const directory = sharedDirectory();
    hooks.beforeLockCreate = () => {
      hooks.beforeLockCreate = () => {};
      writeFileSync(path.join(directory, 'key.result'), 'from the other builder');
    };
    const build = vi.fn(() => Promise.resolve('own'));

    expect(await buildOnceAsync('key', build, { directory })).toBe('from the other builder');

    expect(build).not.toHaveBeenCalled();
    expect(readdirSync(directory)).toEqual(['key.result']);
  });
});
