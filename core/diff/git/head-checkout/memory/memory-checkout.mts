import { mkdtempSync } from 'node:fs';
import path from 'node:path';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';
import { noRelease } from '../../../../../shared/values/no-ops/no-ops.mts';
import { MEMORY_FOLDER } from '../../../../tooling/cache-folder/snapshot-worktree.mts';
import { trackCleanup } from '../../../../tooling/temporary-files.mts';
import { runGit } from '../../repository/command.mts';
import {
  TEMPORARY_WORKTREE_PREFIX,
  trackedWorktree,
  type Worktree,
} from '../../repository/worktree.mts';
import { recordOwner, removeAbandonedFolders } from '../../worktrees/stale-worktrees.mts';
import { canonicalPath, HEAD_DIRECTORY } from '../prepared-checkout.mts';
import type { HeldCheckout } from '../reusable-checkout.mts';

const WORKERS = 4;
const FEWEST_FILES_FOR_WORKERS = 100;

/** Gives back the memory of runs that were killed. */
export function removeAbandonedCheckouts(repositoryRoot: string, parent = MEMORY_FOLDER): void {
  removeAbandonedFolders((args) => runGit(repositoryRoot, args), parent, TEMPORARY_WORKTREE_PREFIX);
}

/** A folder in memory for the head checkout of this run, which goes when the run ends or is stopped. */
export function holdMemoryCheckout(
  repositoryRoot: string,
  parent = MEMORY_FOLDER,
): HeldCheckout | undefined {
  const made = attempt(() => {
    const folder = mkdtempSync(path.join(parent, TEMPORARY_WORKTREE_PREFIX));
    recordOwner(folder);
    return folder;
  });
  if (!made.ok) {
    return undefined;
  }
  const temporaryRoot = made.value;
  const worktreeRoot = path.join(temporaryRoot, HEAD_DIRECTORY);
  const realRepo = canonicalPath(repositoryRoot);
  const worktree: Worktree = trackedWorktree(realRepo, {
    added: { ok: true, value: worktreeRoot },
    worktreeRoot,
    temporaryRoot,
    created: true,
  });
  let forgetStop = noRelease;
  function release(): void {
    forgetStop();
    worktree.remove();
  }
  return {
    realRepo,
    lease: { temporaryRoot, worktreeRoot, release },
    whenStopped: (cleanup) => {
      forgetStop = trackCleanup(cleanup);
    },
    release,
    worktreeAt: () => {
      forgetStop();
      return worktree;
    },
  };
}

export function addMemoryWorktree(
  repositoryRoot: string,
  worktreeRoot: string,
  commitSha: string,
): string {
  runGit(repositoryRoot, [
    '-c',
    `checkout.workers=${String(WORKERS)}`,
    '-c',
    `checkout.thresholdForParallelism=${String(FEWEST_FILES_FOR_WORKERS)}`,
    'worktree',
    'add',
    '--detach',
    worktreeRoot,
    commitSha,
  ]);
  return canonicalPath(worktreeRoot);
}
