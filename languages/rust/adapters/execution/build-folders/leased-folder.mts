import { mkdirSync } from 'node:fs';
import { acquireFileLock, type FileLock } from '../../../../../core/tooling/file-lock.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';

const PARALLEL_RUNS = 32;
const OWNER_ONLY = 0o700;

export type Lease = {
  readonly folder: string;
  readonly release: () => void;
  readonly locked: boolean;
};

function leaseOf(folder: string, user: string): Lease | undefined {
  mkdirSync(folder, { recursive: true, mode: OWNER_ONLY });
  const taken = attempt((): FileLock => acquireFileLock(`${folder}.${user}.lock`));
  if (!taken.ok) {
    return typeof fieldOf(taken.error, 'code') === 'string'
      ? { folder, release: () => undefined, locked: false }
      : undefined;
  }
  return taken.value.acquired ? { folder, release: taken.value.release, locked: true } : undefined;
}

export function firstFree(folder: string, user: string, count: number): Lease | undefined {
  for (const run of Array.from({ length: count }, (_, index) => index + 1)) {
    const lease = leaseOf(run === 1 ? folder : `${folder}-${String(run)}`, user);
    if (lease !== undefined) {
      return lease;
    }
  }
  return undefined;
}

function freeFolder(folder: string, user: string): Lease {
  const lease = firstFree(folder, user, PARALLEL_RUNS);
  if (lease !== undefined) {
    return lease;
  }
  throw new Error(`${String(PARALLEL_RUNS)} runs already build in ${folder}`);
}

/**
 * Runs the operation in the build folder, or in a numbered one beside it while the same user (an
 * analyzer part) of another run is in there. Its reports are written into the folder, so two runs of
 * one project must not share it. A disk without hard links has no lock.
 */
export function withLeasedFolder<Result>(
  folder: string,
  user: string,
  operation: (leased: string) => Result,
): Result {
  const lease = freeFolder(folder, user);
  try {
    return operation(lease.folder);
  } finally {
    lease.release();
  }
}
