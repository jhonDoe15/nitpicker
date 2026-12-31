import { existsSync, mkdirSync, readdirSync, realpathSync, rmSync } from 'node:fs';
import path from 'node:path';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { unlockTree } from '../../../tooling/cache-folder/aged-folders.mts';
import { runGit } from '../repository/command.mts';
import { isSparseWorktree } from '../repository/worktree.mts';
import type { SlotLease } from './checkout-folders.mts';

const OWNER_ONLY = 0o700;
const REMOVAL = { recursive: true, force: true, maxRetries: 10, retryDelay: 100 };
const REV_PARSE = 'rev-parse';
const WORKTREE = 'worktree';
const FORCE = '--force';
const QUIET = '--quiet';
export const HEAD_DIRECTORY = 'head';

export type CheckoutFolders = Pick<SlotLease, 'temporaryRoot' | 'worktreeRoot'>;

export function canonicalPath(folder: string): string {
  return realpathSync.native(folder);
}

function commonGitDir(directory: string): string {
  return canonicalPath(
    runGit(directory, [REV_PARSE, '--path-format=absolute', '--git-common-dir']).trim(),
  );
}

function isValidWorktree(realRepo: string, worktreeRoot: string): boolean {
  const checked = attempt(() => {
    if (!existsSync(path.join(worktreeRoot, '.git')) || isSparseWorktree(worktreeRoot)) {
      return false;
    }
    const top = canonicalPath(runGit(worktreeRoot, [REV_PARSE, '--show-toplevel']).trim());
    return (
      top === canonicalPath(worktreeRoot) && commonGitDir(worktreeRoot) === commonGitDir(realRepo)
    );
  });
  return checked.ok && checked.value;
}

function removeEntry(target: string): void {
  const removed = attempt(() => {
    rmSync(target, REMOVAL);
  });
  if (!removed.ok) {
    unlockTree(target);
    rmSync(target, REMOVAL);
  }
}

export function removeSiblings(temporaryRoot: string): void {
  for (const entry of readdirSync(temporaryRoot)) {
    if (entry !== HEAD_DIRECTORY) {
      removeEntry(path.join(temporaryRoot, entry));
    }
  }
}

function isAttachedBranch(worktreeRoot: string): boolean {
  return attempt(() => runGit(worktreeRoot, ['symbolic-ref', '-q', 'HEAD'])).ok;
}

function updateInPlace(lease: CheckoutFolders, commitSha: string): void {
  removeSiblings(lease.temporaryRoot);
  const currentHead = runGit(lease.worktreeRoot, [REV_PARSE, 'HEAD']).trim();
  attempt(() => runGit(lease.worktreeRoot, ['update-index', '-q', '--refresh']));
  runGit(lease.worktreeRoot, ['reset', '--hard', QUIET]);
  runGit(lease.worktreeRoot, ['clean', '-ffdx', QUIET]);
  if (currentHead !== commitSha || isAttachedBranch(lease.worktreeRoot)) {
    runGit(lease.worktreeRoot, ['checkout', FORCE, '--detach', QUIET, commitSha]);
  }
}

function discardSlot(realRepo: string, lease: CheckoutFolders): void {
  if (existsSync(lease.temporaryRoot)) {
    unlockTree(lease.temporaryRoot);
  }
  attempt(() => runGit(realRepo, [WORKTREE, 'remove', FORCE, FORCE, lease.worktreeRoot]));
  rmSync(lease.temporaryRoot, REMOVAL);
  attempt(() => runGit(realRepo, [WORKTREE, 'prune']));
}

function recreateWorktree(realRepo: string, lease: CheckoutFolders, commitSha: string): void {
  discardSlot(realRepo, lease);
  mkdirSync(lease.temporaryRoot, { recursive: true, mode: OWNER_ONLY });
  runGit(realRepo, [WORKTREE, 'add', '--detach', lease.worktreeRoot, commitSha]);
}

function resolvedCommit(realRepo: string, commitSha: string): string {
  return runGit(realRepo, [
    REV_PARSE,
    '--verify',
    '--end-of-options',
    `${commitSha}^{commit}`,
  ]).trim();
}

export function prepareLeasedWorktree(
  realRepo: string,
  lease: CheckoutFolders,
  commit: string,
): string {
  const commitSha = resolvedCommit(realRepo, commit);
  const reused =
    isValidWorktree(realRepo, lease.worktreeRoot) &&
    attempt(() => {
      updateInPlace(lease, commitSha);
    }).ok;
  if (!reused) {
    recreateWorktree(realRepo, lease, commitSha);
  }
  return canonicalPath(lease.worktreeRoot);
}
