import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../test-support/temporary-roots.mts';
import { acquireFileLock, withWaitedLock } from './file-lock.mts';

const makeRoot = temporaryRootMaker('nitpicker-lock-');

function lockPath() {
  return path.join(makeRoot(), 'dependencies.lock');
}

const WAIT = { timeoutMs: 150, describe: 'the base dependencies did not become ready' };

describe('a lock other processes wait for', () => {
  it('runs the operation while it holds the lock and releases it afterwards', () => {
    const file = lockPath();

    const held = withWaitedLock(file, WAIT, () => existsSync(file));

    expect(held).toBe(true);
    expect(existsSync(file)).toBe(false);
  });
  it('waits for a live holder and names it when the wait runs out', () => {
    const file = lockPath();
    writeFileSync(file, `${String(process.ppid)}\n`);

    expect(() => withWaitedLock(file, WAIT, () => 'ran')).toThrow(
      `the base dependencies did not become ready: pid ${String(process.ppid)} still holds ${file}`,
    );
  });
  it('takes over the lock of a process that is gone', () => {
    const file = lockPath();
    writeFileSync(file, '999999999\n');

    expect(withWaitedLock(file, WAIT, () => 'ran')).toBe('ran');
  });
});

describe('a lock whose process id was reused', () => {
  const REUSED = 43;
  const owner = {
    pid: 42,
    isAlive: () => true,
    identityOf: () => 'boot:2',
  };

  it('is taken over when the process that has the id now started later', () => {
    const file = lockPath();
    writeFileSync(file, `${String(REUSED)}\nboot:1\n`);

    expect(acquireFileLock(file, owner).acquired).toBe(true);
    expect(readFileSync(file, 'utf8')).toBe('42\nboot:2\n');
  });

  it.each(['boot:2\n', '\n', ''])('stays with the holder recorded as %j', (identity) => {
    const file = lockPath();
    writeFileSync(file, `${String(REUSED)}\n${identity}`);

    expect(acquireFileLock(file, owner)).toEqual({ acquired: false, holder: REUSED });
  });
});

describe('taking over a lock whose holder is gone', () => {
  const GONE = 41;
  const STEALER = 42;
  const OTHER = 43;
  const isAlive = (pid: number) => pid === OTHER;

  it('leaves the stale lock while another process is taking it over', () => {
    const file = lockPath();
    writeFileSync(file, `${String(GONE)}\n`);
    writeFileSync(`${file}.steal`, `${String(OTHER)}\n`);

    expect(() => acquireFileLock(file, { pid: STEALER, isAlive })).toThrow(
      `Could not take the lock ${file}`,
    );
    expect(readFileSync(file, 'utf8')).toBe(`${String(GONE)}\n`);
  });
  it('takes the lock over once, removes its guard and leaves no written files behind', () => {
    const file = lockPath();
    writeFileSync(file, `${String(GONE)}\n`);
    writeFileSync(`${file}.steal`, `${String(GONE)}\n`);

    const lock = acquireFileLock(file, { pid: STEALER, isAlive });

    expect(lock.acquired).toBe(true);
    expect(readFileSync(file, 'utf8').split('\n')[0]).toBe(String(STEALER));
    expect(readdirSync(path.dirname(file))).toEqual(['dependencies.lock']);
  });
});

describe('a lock path in an unusual state', () => {
  const GONE = 41;
  const STEALER = 42;
  const OTHER = 43;
  const isAlive = (pid: number) => pid === OTHER;

  it('is taken over when it leads nowhere', () => {
    const file = lockPath();
    symlinkSync(`${file}.gone`, file);

    expect(acquireFileLock(file, { pid: STEALER, isAlive }).acquired).toBe(true);
  });

  it('reports a lock it cannot read', () => {
    const file = lockPath();
    mkdirSync(file);

    expect(() => acquireFileLock(file, { pid: STEALER, isAlive })).toThrow('EISDIR');
  });

  it('reports a lock it cannot create', () => {
    const file = `${lockPath()}/`;

    expect(() => acquireFileLock(file, { pid: STEALER, isAlive })).toThrow('ENOENT');
  });

  it('keeps the lock a live process took while the stale one was being removed', () => {
    const file = lockPath();
    writeFileSync(file, `${String(GONE)}\n`);
    const calls: number[] = [];
    const identityOf = (pid: number) => {
      calls.push(pid);
      if (calls.length > 1) {
        writeFileSync(file, `${String(OTHER)}\n`);
      }
      return undefined;
    };

    expect(acquireFileLock(file, { pid: STEALER, isAlive, identityOf })).toEqual({
      acquired: false,
      holder: OTHER,
    });
  });
});
