import { availableParallelism } from 'node:os';
import { pause } from '../../../../../core/tooling/file-lock.mts';
import { firstFree, type Lease } from '../../execution/build-folders/leased-folder.mts';
import { inWorkspaceBuild } from '../../execution/target-directory.mts';
import type { CargoWorkspace, RustContext } from '../../rust-types.mts';

const USER = 'rust-test-build';
const CORES_PER_BUILD = 4;
const WAIT_STEP_MS = 100;
const WAIT_SHARE = 0.1;

type Crate = {
  readonly context: RustContext;
  readonly workspace: CargoWorkspace;
  readonly cores?: number;
};

function waitedLease(folder: string, folders: number, waitMs: number): Lease | undefined {
  const attempts = Array.from(
    { length: Math.ceil(waitMs / WAIT_STEP_MS) + 1 },
    (_, index) => index,
  );
  for (const attempt of attempts) {
    if (attempt > 0) {
      pause(WAIT_STEP_MS);
    }
    const lease = firstFree(folder, USER, folders);
    if (lease !== undefined) {
      return lease;
    }
  }
  return undefined;
}

export function inSharedBuild<Result>(
  { context, workspace, cores = availableParallelism() }: Crate,
  operation: (build: RustContext) => Result,
): Result {
  const build = inWorkspaceBuild(context, workspace, 'tests');
  const folders = Math.max(1, Math.floor(cores / CORES_PER_BUILD));
  const lease = waitedLease(build.targetDirectory, folders, context.timeoutMs * WAIT_SHARE);
  if (lease?.locked !== true) {
    return operation(context);
  }
  try {
    return operation({ ...build, targetDirectory: lease.folder });
  } finally {
    lease.release();
  }
}
