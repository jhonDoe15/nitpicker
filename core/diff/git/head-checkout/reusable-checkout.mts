import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readdirSync, realpathSync, rmSync } from 'node:fs';
import path from 'node:path';
import { firstErrorLine } from '../../../../shared/messages/error-chain.mts';
import { containedPath } from '../../../../shared/paths/contained-path.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { unlockTree } from '../../../tooling/cache-folder/aged-folders.mts';
import { headCheckoutsRoot } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { pause } from '../../../tooling/file-lock.mts';
import { trackCleanup } from '../../../tooling/temporary-files.mts';
import { runGit } from '../repository/command.mts';
import { addTemporaryWorktree, isSparseWorktree, type Worktree } from '../repository/worktree.mts';
import { leaseCheckoutSlot, type SlotLease, useCheckoutFolder } from './checkout-folders.mts';

const HASH_LENGTH = 16;
const OWNER_ONLY = 0o700;
const CLEAN_ATTEMPTS = 5;
const CLEAN_RETRY_DELAY_MS = 100;
const REMOVAL_RETRIES = 10;
const REMOVAL_RETRY_DELAY_MS = 100;
const HEAD_DIRECTORY = 'head';
const FORCE = '--force';
const QUIET = '--quiet';
const WORKTREE = 'worktree';
const REV_PARSE = 'rev-parse';

export type ReusableHeadRequest = {
  readonly commitSha: string;
  readonly directoryName: string;
  readonly cone?: readonly string[] | undefined;
  readonly environment?: NodeJS.ProcessEnv | undefined;
};

type WarnedReusableHeadRequest = ReusableHeadRequest & {
  readonly warn: ((message: string) => void) | undefined;
};

function canonicalPath(folder: string): string {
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
    rmSync(target, {
      recursive: true,
      force: true,
      maxRetries: REMOVAL_RETRIES,
      retryDelay: REMOVAL_RETRY_DELAY_MS,
    });
  });
  if (!removed.ok) {
    unlockTree(target);
    rmSync(target, {
      recursive: true,
      force: true,
      maxRetries: REMOVAL_RETRIES,
      retryDelay: REMOVAL_RETRY_DELAY_MS,
    });
  }
}

function removeSiblings(temporaryRoot: string): void {
  for (const entry of readdirSync(temporaryRoot)) {
    if (entry !== HEAD_DIRECTORY) {
      removeEntry(path.join(temporaryRoot, entry));
    }
  }
}

function isAttachedBranch(worktreeRoot: string): boolean {
  return attempt(() => runGit(worktreeRoot, ['symbolic-ref', '-q', 'HEAD'])).ok;
}

function updateInPlace(lease: SlotLease, commitSha: string): void {
  removeSiblings(lease.temporaryRoot);
  const currentHead = runGit(lease.worktreeRoot, [REV_PARSE, 'HEAD']).trim();
  attempt(() => runGit(lease.worktreeRoot, ['update-index', '-q', '--refresh']));
  runGit(lease.worktreeRoot, ['reset', '--hard', QUIET]);
  runGit(lease.worktreeRoot, ['clean', '-ffdx', QUIET]);
  if (currentHead !== commitSha || isAttachedBranch(lease.worktreeRoot)) {
    runGit(lease.worktreeRoot, ['checkout', FORCE, '--detach', QUIET, commitSha]);
  }
}

function discardSlot(realRepo: string, lease: SlotLease): void {
  if (existsSync(lease.temporaryRoot)) {
    unlockTree(lease.temporaryRoot);
  }
  attempt(() => runGit(realRepo, [WORKTREE, 'remove', FORCE, FORCE, lease.worktreeRoot]));
  rmSync(lease.temporaryRoot, {
    recursive: true,
    force: true,
    maxRetries: REMOVAL_RETRIES,
    retryDelay: REMOVAL_RETRY_DELAY_MS,
  });
  attempt(() => runGit(realRepo, [WORKTREE, 'prune']));
}

function recreateWorktree(realRepo: string, lease: SlotLease, commitSha: string): void {
  discardSlot(realRepo, lease);
  mkdirSync(lease.temporaryRoot, { recursive: true, mode: OWNER_ONLY });
  runGit(realRepo, [WORKTREE, 'add', '--detach', lease.worktreeRoot, commitSha]);
}

function prepareLeasedWorktree(realRepo: string, lease: SlotLease, commitSha: string): string {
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

function cleanWithRetries(lease: SlotLease): unknown {
  let lastError: unknown;
  for (const index of Array.from({ length: CLEAN_ATTEMPTS }, (_, attemptIndex) => attemptIndex)) {
    if (index > 0) {
      pause(CLEAN_RETRY_DELAY_MS);
    }
    const cleaned = attempt(() => {
      removeSiblings(lease.temporaryRoot);
      if (existsSync(path.join(lease.worktreeRoot, '.git'))) {
        runGit(lease.worktreeRoot, ['clean', '-ffdx', QUIET]);
      }
    });
    if (cleaned.ok) {
      return undefined;
    }
    lastError = cleaned.error;
  }
  return lastError;
}

function cleanupWarning(worktreeRoot: string, error: unknown): string {
  const reason = firstErrorLine(error);
  return (
    `could not clean the reusable head checkout ${worktreeRoot} (${reason}); ` +
    'it will be cleaned on the next run'
  );
}

function resolvedCommit(realRepo: string, commitSha: string): string {
  return runGit(realRepo, [
    REV_PARSE,
    '--verify',
    '--end-of-options',
    `${commitSha}^{commit}`,
  ]).trim();
}

function acquireReusableSlot(
  repositoryRoot: string,
  environment: NodeJS.ProcessEnv | undefined,
): { readonly realRepo: string; readonly lease: SlotLease } | undefined {
  const acquired = attempt(() => {
    const checkoutsRoot = headCheckoutsRoot(environment);
    if (checkoutsRoot === undefined) {
      return undefined;
    }
    const realRepo = canonicalPath(repositoryRoot);
    const repoKey = createHash('sha256').update(realRepo).digest('hex').slice(0, HASH_LENGTH);
    const projectFolder = containedPath(checkoutsRoot, repoKey, {
      outside: (folder) => `checkout folder ${folder} leaves ${checkoutsRoot}`,
    });
    if (!useCheckoutFolder(projectFolder, realRepo)) {
      return undefined;
    }
    const lease = leaseCheckoutSlot(projectFolder);
    return lease === undefined ? undefined : { realRepo, lease };
  });
  return acquired.ok ? acquired.value : undefined;
}

function leasedWorktree(realRepo: string, lease: SlotLease, commitSha: string): string {
  const prepared = attempt(() =>
    prepareLeasedWorktree(realRepo, lease, resolvedCommit(realRepo, commitSha)),
  );
  if (!prepared.ok) {
    lease.release();
    throw prepared.error;
  }
  return prepared.value;
}

function worktreeHandle(
  lease: SlotLease,
  worktreeRoot: string,
  forget: () => void,
): { readonly worktree: Worktree; readonly release: () => void } {
  const temporaryRoot = path.dirname(worktreeRoot);
  let released = false;
  function releaseSlot(): unknown {
    if (released) {
      return undefined;
    }
    released = true;
    const error = cleanWithRetries(lease);
    lease.release();
    return error;
  }
  function remove(): string | undefined {
    forget();
    const cleanupError = releaseSlot();
    return cleanupError === undefined ? undefined : cleanupWarning(worktreeRoot, cleanupError);
  }
  return {
    worktree: { added: { ok: true, value: worktreeRoot }, worktreeRoot, temporaryRoot, remove },
    release: () => {
      releaseSlot();
    },
  };
}

export function addReusableHeadWorktree(
  repositoryRoot: string,
  request: ReusableHeadRequest,
): Worktree {
  if (request.directoryName !== HEAD_DIRECTORY || (request.cone?.length ?? 0) > 0) {
    return addTemporaryWorktree(repositoryRoot, request);
  }
  const exit: { release?: () => void } = {};
  const forget = trackCleanup(() => {
    exit.release?.();
  });
  const acquired = acquireReusableSlot(repositoryRoot, request.environment);
  if (acquired === undefined) {
    forget();
    return addTemporaryWorktree(repositoryRoot, request);
  }
  const prepared = attempt(() =>
    leasedWorktree(acquired.realRepo, acquired.lease, request.commitSha),
  );
  if (!prepared.ok) {
    forget();
    throw prepared.error;
  }
  const handle = worktreeHandle(acquired.lease, prepared.value, forget);
  exit.release = handle.release;
  return handle.worktree;
}

export async function withReusableHeadWorktreeAsync<T>(
  repositoryRoot: string,
  { warn, ...request }: WarnedReusableHeadRequest,
  operation: (worktreeRoot: string) => Promise<T>,
): Promise<T> {
  const worktree = addReusableHeadWorktree(repositoryRoot, request);
  try {
    const result = await operation(worktree.worktreeRoot);
    const warning = worktree.remove();
    if (warning !== undefined) {
      warn?.(warning);
    }
    return result;
  } catch (error) {
    const warning = worktree.remove();
    if (warning !== undefined) {
      attempt(() => {
        warn?.(warning);
      });
    }
    throw error;
  }
}
