import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { realTemporaryDirectory } from '../temporary-files.mts';
import {
  HEAD_CHECKOUTS_FOLDER,
  headCheckoutsRoot,
  isSnapshotWorktreeEntry,
  MEMORY_FOLDER,
  REUSABLE_HEAD_PREFIX,
  snapshotWorktreeFolder,
} from './snapshot-worktree.mts';
import { temporaryCacheFolder } from './writable-folder.mts';

const HASH = '0123456789abcdef';
const leftovers: string[] = [];

function makeTemp(prefix: string): string {
  const folder = realpathSync.native(mkdtempSync(path.join(tmpdir(), prefix)));
  leftovers.push(folder);
  return folder;
}

afterEach(() => {
  vi.restoreAllMocks();
  for (const folder of leftovers.splice(0)) {
    rmSync(folder, { recursive: true, force: true });
  }
});

describe('headCheckoutsRoot', () => {
  it('resolves the real path under an absolute XDG_CACHE_HOME', () => {
    const scratch = makeTemp('nitpicker-snap-root-');
    const realCache = path.join(scratch, 'real');
    const linkedCache = path.join(scratch, 'link');
    mkdirSync(realCache);
    symlinkSync(realCache, linkedCache, 'junction');

    const root = headCheckoutsRoot({ XDG_CACHE_HOME: linkedCache });

    expect(root).toBe(path.join(realCache, 'nitpicker', HEAD_CHECKOUTS_FOLDER));
  });

  it('ignores relative or empty XDG_CACHE_HOME per XDG spec and handles blocked folders', () => {
    const cache = makeTemp('nitpicker-snap-blocked-');
    mkdirSync(path.join(cache, 'nitpicker'), { recursive: true });
    writeFileSync(path.join(cache, 'nitpicker', HEAD_CHECKOUTS_FOLDER), 'file');

    expect(headCheckoutsRoot({ XDG_CACHE_HOME: cache })).toBeUndefined();

    const homeHead = path.join(
      homedir(),
      '.cache',
      'nitpicker',
      HEAD_CHECKOUTS_FOLDER,
      HASH,
      REUSABLE_HEAD_PREFIX,
      'head',
    );
    expect(snapshotWorktreeFolder(homeHead, { XDG_CACHE_HOME: 'relative/cache' })).toBe(homeHead);
    expect(snapshotWorktreeFolder(homeHead, { XDG_CACHE_HOME: '' })).toBe(homeHead);
    expect(snapshotWorktreeFolder(homeHead)).toBe(homeHead);
  });

  it('returns undefined when neither preferred nor fallback cache folder is writable', () => {
    const scratch = makeTemp('nitpicker-snap-unwritable-');
    const blocked = path.join(scratch, 'blocker');
    writeFileSync(blocked, 'file');
    vi.stubEnv('TMPDIR', blocked);
    vi.stubEnv('TMP', blocked);
    vi.stubEnv('TEMP', blocked);

    expect(headCheckoutsRoot({ XDG_CACHE_HOME: blocked })).toBeUndefined();
    vi.unstubAllEnvs();
  });
});

describe('snapshotWorktreeFolder and isSnapshotWorktreeEntry', () => {
  it.each([
    ['temporary', realTemporaryDirectory()],
    ['memory', MEMORY_FOLDER],
  ])('recognizes worktree roots in the %s folder and nested files', (_name, folder) => {
    const worktree = path.join(folder, 'nitpicker-diff-abc', 'head');
    const nested = path.join(worktree, 'packages', 'app');

    expect(snapshotWorktreeFolder(worktree)).toBe(worktree);
    expect(snapshotWorktreeFolder(nested)).toBe(worktree);
    expect(isSnapshotWorktreeEntry(path.dirname(worktree))).toBe(true);
    expect(isSnapshotWorktreeEntry(nested)).toBe(true);
  });

  it('recognizes reusable head checkouts under XDG_CACHE_HOME, symlinks, and fallback cache', () => {
    const scratch = makeTemp('nitpicker-snap-reuse-');
    const realCache = path.join(scratch, 'real');
    const linkedCache = path.join(scratch, 'link');
    mkdirSync(realCache);
    symlinkSync(realCache, linkedCache, 'junction');
    const environment = { XDG_CACHE_HOME: realCache };
    const slotOne = path.join(
      realCache,
      'nitpicker',
      HEAD_CHECKOUTS_FOLDER,
      HASH,
      REUSABLE_HEAD_PREFIX,
      'head',
    );
    const linkedSlotOne = path.join(
      linkedCache,
      'nitpicker',
      HEAD_CHECKOUTS_FOLDER,
      HASH,
      REUSABLE_HEAD_PREFIX,
      'head',
    );
    mkdirSync(path.join(slotOne, 'src'), { recursive: true });
    const slotTwo = path.join(
      realCache,
      'nitpicker',
      HEAD_CHECKOUTS_FOLDER,
      HASH,
      `${REUSABLE_HEAD_PREFIX}-2`,
      'head',
    );
    const fallbackHead = path.join(
      temporaryCacheFolder(),
      HEAD_CHECKOUTS_FOLDER,
      HASH,
      REUSABLE_HEAD_PREFIX,
      'head',
    );

    expect(snapshotWorktreeFolder(path.join(linkedSlotOne, 'src'), environment)).toBe(slotOne);
    expect(snapshotWorktreeFolder(slotTwo, environment)).toBe(slotTwo);
    expect(snapshotWorktreeFolder(fallbackHead, environment)).toBe(fallbackHead);
    expect(isSnapshotWorktreeEntry(path.dirname(linkedSlotOne))).toBe(true);
    expect(isSnapshotWorktreeEntry(path.join(slotTwo, 'Cargo.toml'))).toBe(true);
  });

  it('rejects paths outside snapshots or with invalid slot shapes', () => {
    const nonTempRoot = path.join(
      path.sep,
      'var',
      'cache-test',
      'nitpicker',
      HEAD_CHECKOUTS_FOLDER,
    );
    const environment = { XDG_CACHE_HOME: path.join(path.sep, 'var', 'cache-test') };
    const candidates = [
      realTemporaryDirectory(),
      path.dirname(realTemporaryDirectory()),
      path.join(path.sep, 'var', 'cache-test'),
      path.join(realTemporaryDirectory(), 'other-dir', 'head'),
      path.join(realTemporaryDirectory(), 'nitpicker-diff-abc'),
      path.join(realTemporaryDirectory(), 'nitpicker-diff-abc', 'other'),
      nonTempRoot,
      path.join(nonTempRoot, HASH),
      path.join(nonTempRoot, HASH, REUSABLE_HEAD_PREFIX),
      path.join(nonTempRoot, 'not-a-hash', REUSABLE_HEAD_PREFIX, 'head'),
      path.join(nonTempRoot, HASH, `${REUSABLE_HEAD_PREFIX}-0`, 'head'),
      path.join(nonTempRoot, HASH, REUSABLE_HEAD_PREFIX, 'base'),
    ];

    expect(candidates.map((candidate) => snapshotWorktreeFolder(candidate, environment))).toEqual(
      candidates.map(() => undefined),
    );
    expect(isSnapshotWorktreeEntry(path.join(path.sep, 'var', 'cache-test'))).toBe(false);
    expect(
      isSnapshotWorktreeEntry(path.join(nonTempRoot, 'not-a-hash', REUSABLE_HEAD_PREFIX)),
    ).toBe(false);
    expect(isSnapshotWorktreeEntry(path.join(nonTempRoot, HASH, 'other-slot'))).toBe(false);
  });
});
