import { availableParallelism } from 'node:os';
import { pause } from '../../../../../core/tooling/file-lock.mts';
import { firstFree, type Lease } from '../../execution/build-folders/leased-folder.mts';
import { inWorkspaceBuild } from '../../execution/target-directory.mts';
import type { CargoWorkspace, RustContext } from '../../rust-types.mts';

const USER = 'rust-test-build';
const CORES_PER_BUILD = 4;
const WAIT_STEP_MS = 100;
const LONGEST_WAIT_MS = 5 * 60 * 1000;

type Limits = { readonly cores?: number; readonly waitMs?: number };

function waitedLease(
  folder: string,
  { cores = availableParallelism(), waitMs = LONGEST_WAIT_MS }: Limits,
): Lease | undefined {
  const folders = Math.max(1, Math.floor(cores / CORES_PER_BUILD));
  const deadline = Date.now() + waitMs;
  let lease = firstFree(folder, USER, folders);
  while (lease === undefined && Date.now() < deadline) {
    pause(WAIT_STEP_MS);
    lease = firstFree(folder, USER, folders);
  }
  return lease;
}

export function inSharedBuild<Result>(
  context: RustContext,
  workspace: CargoWorkspace,
  operation: (build: RustContext) => Result,
  limits: Limits = {},
): Result {
  const build = inWorkspaceBuild(context, workspace, 'tests');
  const lease = waitedLease(build.targetDirectory, limits);
  if (lease === undefined) {
    return operation(context);
  }
  try {
    return operation({ ...build, targetDirectory: lease.folder });
  } finally {
    lease.release();
  }
}
