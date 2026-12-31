import { mkdirSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { acquireFileLock } from '../../../tooling/file-lock.mts';
import { REUSABLE_HEAD_PREFIX } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { useAgedFolder } from '../../../tooling/cache-folder/aged-folders.mts';
import { attempt, valueOr } from '../../../../shared/values/attempt/attempt.mts';
import { runGit } from '../repository/command.mts';

const OWNER_ONLY = 0o700;
const PARALLEL_SLOTS = 32;
const SLOT_LOCK = /^nitpicker-diff-head(?:-[1-9]\d*)?\.lock$/u;

const heldLocks = new Set<string>();

export type SlotLease = {
  readonly temporaryRoot: string;
  readonly worktreeRoot: string;
  readonly release: () => void;
};

function hasActiveSlotLock(folder: string): boolean {
  const entries = valueOr(() => readdirSync(folder), []);
  for (const entry of entries) {
    if (!SLOT_LOCK.test(entry)) {
      continue;
    }
    const lockPath = path.resolve(folder, entry);
    if (heldLocks.has(lockPath)) {
      return true;
    }
    const taken = attempt(() => acquireFileLock(lockPath));
    if (!(taken.ok && taken.value.acquired)) {
      return true;
    }
    taken.value.release();
  }
  return false;
}

export function useCheckoutFolder(folder: string, source: string, now = new Date()): boolean {
  return useAgedFolder(folder, source, {
    now,
    describe: 'the head checkout folders are in use',
    lock: 'required',
    isActive: hasActiveSlotLock,
    afterRetire: (repositoryRoot) => {
      attempt(() => runGit(repositoryRoot, ['worktree', 'prune']));
    },
  });
}

function slotNameOf(index: number): string {
  return index === 1 ? REUSABLE_HEAD_PREFIX : `${REUSABLE_HEAD_PREFIX}-${String(index)}`;
}

export function leaseCheckoutSlot(
  projectFolder: string,
  count = PARALLEL_SLOTS,
): SlotLease | undefined {
  const created = attempt(() => {
    mkdirSync(projectFolder, { recursive: true, mode: OWNER_ONLY });
  });
  if (!created.ok) {
    return undefined;
  }
  for (const slot of Array.from({ length: count }, (_, index) => index + 1)) {
    const name = slotNameOf(slot);
    const lockPath = path.resolve(projectFolder, `${name}.lock`);
    if (heldLocks.has(lockPath)) {
      continue;
    }
    const taken = attempt(() => acquireFileLock(lockPath));
    if (taken.ok && taken.value.acquired) {
      heldLocks.add(lockPath);
      const temporaryRoot = path.join(projectFolder, name);
      const releaseLock = taken.value.release;
      return {
        temporaryRoot,
        worktreeRoot: path.join(temporaryRoot, 'head'),
        release: () => {
          heldLocks.delete(lockPath);
          releaseLock();
        },
      };
    }
  }
  return undefined;
}
