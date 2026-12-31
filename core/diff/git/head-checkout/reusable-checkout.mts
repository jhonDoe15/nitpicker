import { createHash } from 'node:crypto';
import { existsSync } from 'node:fs';
import path from 'node:path';
import { firstErrorLine } from '../../../../shared/messages/error-chain.mts';
import { containedPath } from '../../../../shared/paths/contained-path.mts';
import { attempt } from '../../../../shared/values/attempt/attempt.mts';
import { headCheckoutsRoot } from '../../../tooling/cache-folder/snapshot-worktree.mts';
import { pause } from '../../../tooling/file-lock.mts';
import { trackCleanup } from '../../../tooling/temporary-files.mts';
import { runGit } from '../repository/command.mts';
import { addTemporaryWorktree, type Worktree } from '../repository/worktree.mts';
import { leaseCheckoutSlot, type SlotLease, useCheckoutFolder } from './checkout-folders.mts';
import {
  canonicalPath,
  HEAD_DIRECTORY,
  prepareLeasedWorktree,
  removeSiblings,
} from './prepared-checkout.mts';

const HASH_LENGTH = 16;
const CLEAN_ATTEMPTS = 5;
const CLEAN_RETRY_DELAY_MS = 100;

export type ReusableHeadRequest = {
  readonly commitSha: string;
  readonly directoryName: string;
  readonly cone?: readonly string[] | undefined;
  readonly environment?: NodeJS.ProcessEnv | undefined;
};

type WarnedReusableHeadRequest = ReusableHeadRequest & {
  readonly warn: ((message: string) => void) | undefined;
};

function cleanWithRetries(lease: SlotLease): unknown {
  let lastError: unknown;
  for (let index = 0; index < CLEAN_ATTEMPTS; index += 1) {
    if (index > 0) {
      pause(CLEAN_RETRY_DELAY_MS);
    }
    const cleaned = attempt(() => {
      removeSiblings(lease.temporaryRoot);
      if (existsSync(path.join(lease.worktreeRoot, '.git'))) {
        runGit(lease.worktreeRoot, ['clean', '-ffdx', '--quiet']);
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

export type HeldCheckout = {
  readonly realRepo: string;
  readonly lease: SlotLease;
  readonly whenStopped: (cleanup: () => void) => void;
  readonly release: () => void;
  readonly worktreeAt: (worktreeRoot: string) => Worktree;
};

export function holdHeadCheckout(
  repositoryRoot: string,
  environment: NodeJS.ProcessEnv | undefined,
): HeldCheckout | undefined {
  let onExit: () => void = () => undefined;
  const forget = trackCleanup(() => {
    onExit();
  });
  const acquired = acquireReusableSlot(repositoryRoot, environment);
  if (acquired === undefined) {
    forget();
    return undefined;
  }
  return {
    ...acquired,
    whenStopped: (cleanup) => {
      onExit = cleanup;
    },
    release: () => {
      forget();
      acquired.lease.release();
    },
    worktreeAt: (worktreeRoot) => {
      const handle = worktreeHandle(acquired.lease, worktreeRoot, forget);
      onExit = handle.release;
      return handle.worktree;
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
  const held = holdHeadCheckout(repositoryRoot, request.environment);
  if (held === undefined) {
    return addTemporaryWorktree(repositoryRoot, request);
  }
  const prepared = attempt(() =>
    prepareLeasedWorktree(held.realRepo, held.lease, request.commitSha),
  );
  if (!prepared.ok) {
    held.release();
    throw prepared.error;
  }
  return held.worktreeAt(prepared.value);
}

export function withReusableHeadWorktreeAsync<T>(
  repositoryRoot: string,
  { warn, ...request }: WarnedReusableHeadRequest,
  operation: (worktreeRoot: string) => Promise<T>,
): Promise<T> {
  return withHeadWorktree(() => addReusableHeadWorktree(repositoryRoot, request), warn, operation);
}

export async function withHeadWorktree<T>(
  added: () => Worktree,
  warn: WarnedReusableHeadRequest['warn'],
  operation: (worktreeRoot: string) => Promise<T>,
): Promise<T> {
  const worktree = added();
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
