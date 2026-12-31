import { mkdirSync, readdirSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../test-support/temporary-roots.mts';
import { useGitFixtures } from '../test-support/git-repository.mts';
import { runGit } from '../repository/command.mts';
import { REUSABLE_HEAD_PREFIX } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { leaseCheckoutSlot, useCheckoutFolder } from './checkout-folders.mts';

const temporaryRoot = temporaryRootMaker('nitpicker-checkout-folders-');
const { createGitRepository } = useGitFixtures();
const REFERENCE_TIME = new Date('2026-07-01T00:00:00Z');
const ONE_DAY_MS = 86_400_000;
const USED = '1'.repeat(16);
const RECENT = '2'.repeat(16);
const OLD = '3'.repeat(16);
const GONE = '4'.repeat(16);

function touchAge(folder: string, ageDays: number): void {
  const timestamp = new Date(REFERENCE_TIME.getTime() - ageDays * ONE_DAY_MS);
  utimesSync(folder, timestamp, timestamp);
}

function seedCheckout(root: string, name: string, ageDays: number, source?: string): string {
  const folder = path.join(root, name);
  const head = path.join(folder, REUSABLE_HEAD_PREFIX, 'head');
  mkdirSync(head, { recursive: true });
  writeFileSync(path.join(head, 'tracked.txt'), 'content\n');
  if (source !== undefined) {
    writeFileSync(path.join(folder, 'source-folder'), source);
  }
  touchAge(folder, ageDays);
  return folder;
}

describe('useCheckoutFolder', () => {
  it('removes unused folders after two weeks, prunes their git worktree, and leaves recent ones', () => {
    const root = temporaryRoot();
    const repository = createGitRepository({ 'a.txt': 'a\n' });
    const oldFolder = path.join(root, OLD);
    mkdirSync(path.join(oldFolder, REUSABLE_HEAD_PREFIX), { recursive: true });
    runGit(repository.root, [
      'worktree',
      'add',
      '--detach',
      path.join(oldFolder, REUSABLE_HEAD_PREFIX, 'head'),
      repository.baseSha,
    ]);
    writeFileSync(path.join(oldFolder, 'source-folder'), repository.root);
    touchAge(oldFolder, 15);
    seedCheckout(root, RECENT, 13, root);
    seedCheckout(root, 'keep', 100);

    expect(useCheckoutFolder(path.join(root, USED), root, REFERENCE_TIME)).toBe(true);

    expect(readdirSync(root).toSorted()).toEqual([USED, RECENT, 'keep']);
    expect(runGit(repository.root, ['worktree', 'list', '--porcelain'])).not.toContain(OLD);
  });

  it('keeps folders with active same-process or cross-process locks and removes stale-lock ones', () => {
    const root = temporaryRoot();
    const goneSource = path.join(root, 'missing-repo');
    seedCheckout(root, GONE, 2, goneSource);
    seedCheckout(root, RECENT, 0, goneSource);

    const crossProcess = seedCheckout(root, OLD, 20, root);
    writeFileSync(
      path.join(crossProcess, `${REUSABLE_HEAD_PREFIX}.lock`),
      `${String(process.ppid)}\n`,
    );

    const sameProcess = seedCheckout(root, 'f'.repeat(16), 20, root);
    const held = leaseCheckoutSlot(sameProcess, 2);
    expect(held?.temporaryRoot).toBe(path.join(sameProcess, REUSABLE_HEAD_PREFIX));

    const staleLock = seedCheckout(root, 'e'.repeat(16), 20, root);
    writeFileSync(path.join(staleLock, `${REUSABLE_HEAD_PREFIX}.lock`), '2147483640\n');

    for (const folder of [crossProcess, sameProcess, staleLock]) {
      touchAge(folder, 20);
    }

    try {
      expect(useCheckoutFolder(path.join(root, USED), root, REFERENCE_TIME)).toBe(true);
      expect(readdirSync(root).toSorted()).toEqual([USED, RECENT, OLD, 'f'.repeat(16)]);
      expect(statSync(path.join(root, USED)).mtime).toEqual(REFERENCE_TIME);
    } finally {
      held?.release();
    }
  });

  it('keeps an old folder when checking its slot lock fails, and returns false when folders.lock is blocked', () => {
    const root = temporaryRoot();
    const locked = seedCheckout(root, OLD, 20, root);
    mkdirSync(path.join(locked, `${REUSABLE_HEAD_PREFIX}.lock`));
    touchAge(locked, 20);

    expect(useCheckoutFolder(path.join(root, USED), root, REFERENCE_TIME)).toBe(true);
    expect(readdirSync(root).toSorted()).toEqual([USED, OLD]);

    const blockedRoot = temporaryRoot();
    mkdirSync(path.join(blockedRoot, 'folders.lock'));
    expect(useCheckoutFolder(path.join(blockedRoot, USED), blockedRoot, REFERENCE_TIME)).toBe(
      false,
    );
  });
});

describe('leaseCheckoutSlot', () => {
  it('isolates overlapping same-process leases across numbered slots without stealing slot 1', () => {
    const folder = temporaryRoot();
    const first = leaseCheckoutSlot(folder, 2);
    const second = leaseCheckoutSlot(folder, 2);
    const third = leaseCheckoutSlot(folder, 2);

    try {
      expect(first?.temporaryRoot).toBe(path.join(folder, REUSABLE_HEAD_PREFIX));
      expect(second?.temporaryRoot).toBe(path.join(folder, `${REUSABLE_HEAD_PREFIX}-2`));
      expect(third).toBeUndefined();
    } finally {
      first?.release();
      second?.release();
    }

    const reused = leaseCheckoutSlot(folder, 2);
    expect(reused?.temporaryRoot).toBe(path.join(folder, REUSABLE_HEAD_PREFIX));
    reused?.release();
  });

  it('skips a broken slot lock and returns undefined when all slots or project folder are blocked', () => {
    const folder = temporaryRoot();
    mkdirSync(path.join(folder, `${REUSABLE_HEAD_PREFIX}.lock`));

    const second = leaseCheckoutSlot(folder, 2);
    expect(second?.temporaryRoot).toBe(path.join(folder, `${REUSABLE_HEAD_PREFIX}-2`));
    second?.release();

    mkdirSync(path.join(folder, `${REUSABLE_HEAD_PREFIX}-2.lock`));
    expect(leaseCheckoutSlot(folder, 2)).toBeUndefined();

    const blockedProject = path.join(temporaryRoot(), 'blocker');
    writeFileSync(blockedProject, 'file');
    expect(leaseCheckoutSlot(blockedProject, 2)).toBeUndefined();
  });
});
