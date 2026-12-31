import {
  chmodSync,
  existsSync,
  mkdirSync,
  readdirSync,
  statSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { temporaryRootMaker } from '../../test-support/temporary-roots.mts';
import { unlockTree, useAgedFolder } from './aged-folders.mts';

const temporaryRoot = temporaryRootMaker('nitpicker-aged-folders-');
const DAY_MS = 24 * 60 * 60 * 1000;
const NOW = new Date('2026-06-15T12:00:00Z');
const USED = 'a'.repeat(16);
const RECENT = 'b'.repeat(16);
const OLD = 'c'.repeat(16);
const GONE = 'd'.repeat(16);

function agedFolder(folder: string, days: number, source?: string): void {
  mkdirSync(path.join(folder, 'slot'), { recursive: true });
  writeFileSync(path.join(folder, 'slot', 'item.txt'), 'x');
  if (source !== undefined) {
    writeFileSync(path.join(folder, 'source-folder'), source);
  }
  const at = new Date(NOW.getTime() - days * DAY_MS);
  utimesSync(folder, at, at);
}

describe('unlockTree', () => {
  it('unlocks read-only directories and files while skipping symlinks and missing paths', () => {
    const root = temporaryRoot();
    const outside = temporaryRoot();
    const outsideFile = path.join(outside, 'secret.txt');
    writeFileSync(outsideFile, 'keep');
    chmodSync(outsideFile, 0o400);
    const target = path.join(root, 'locked');
    const nested = path.join(target, 'inner');
    const file = path.join(nested, 'data.txt');
    mkdirSync(nested, { recursive: true });
    writeFileSync(file, 'x');
    symlinkSync(outsideFile, path.join(target, 'file-link'));
    symlinkSync(outside, path.join(target, 'dir-link'));
    chmodSync(file, 0o400);
    chmodSync(nested, 0o500);
    chmodSync(target, 0o500);

    unlockTree(path.join(root, 'missing'));
    unlockTree(path.join(target, 'file-link'));
    unlockTree(target);

    expect(statSync(nested).mode & 0o700).toBe(0o700);
    expect(statSync(file).mode & 0o600).toBe(0o600);
    expect(statSync(outsideFile).mode & 0o777).toBe(0o400);
    chmodSync(outsideFile, 0o600);
  });
});

describe('useAgedFolder', () => {
  it('retires expired folders, invokes afterRetire for live sources, and skips active folders', () => {
    const root = temporaryRoot();
    const afterRetire = vi.fn();
    agedFolder(path.join(root, OLD), 15, root);
    agedFolder(path.join(root, GONE), 2, path.join(root, 'missing-source'));
    agedFolder(path.join(root, RECENT), 13, root);
    agedFolder(path.join(root, 'e'.repeat(16)), 20, root);
    agedFolder(path.join(root, 'f'.repeat(16)), 20);
    agedFolder(path.join(root, 'keep'), 100);

    const ok = useAgedFolder(path.join(root, USED), root, {
      now: NOW,
      describe: 'test folders',
      isActive: (folder) => path.basename(folder) === 'e'.repeat(16),
      afterRetire,
    });

    expect(ok).toBe(true);
    expect(readdirSync(root).toSorted()).toEqual([USED, RECENT, 'e'.repeat(16), 'keep']);
    expect(afterRetire).toHaveBeenCalledTimes(1);
    expect(afterRetire).toHaveBeenCalledWith(root);
    expect(statSync(path.join(root, USED)).mtime).toEqual(NOW);
  });

  it('respects a required lock when folders.lock cannot be taken and handles blocked paths', () => {
    const root = temporaryRoot();
    mkdirSync(path.join(root, 'folders.lock'));

    expect(
      useAgedFolder(path.join(root, USED), root, {
        now: NOW,
        describe: 'locked',
        lock: 'required',
      }),
    ).toBe(false);
    expect(existsSync(path.join(root, USED))).toBe(false);

    expect(
      useAgedFolder(path.join(root, USED), root, {
        now: NOW,
        describe: 'unlocked fallback',
        lock: 'preferred',
      }),
    ).toBe(true);
    expect(existsSync(path.join(root, USED))).toBe(true);

    const blockedRoot = path.join(temporaryRoot(), 'blocker');
    writeFileSync(blockedRoot, 'file');
    expect(
      useAgedFolder(path.join(blockedRoot, USED), root, {
        now: NOW,
        describe: 'blocked parent',
      }),
    ).toBe(false);

    const blockedFolderRoot = temporaryRoot();
    mkdirSync(path.join(blockedFolderRoot, 'folders.lock'));
    writeFileSync(path.join(blockedFolderRoot, USED), 'file');
    expect(
      useAgedFolder(path.join(blockedFolderRoot, USED), root, {
        now: NOW,
        describe: 'blocked target',
        lock: 'preferred',
      }),
    ).toBe(false);
  });
});
