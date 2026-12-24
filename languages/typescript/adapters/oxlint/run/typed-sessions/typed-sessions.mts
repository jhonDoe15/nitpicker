import { resolveMaxParallel } from '../../../../../../shared/processes/machine-capacity.mts';
import {
  type KeptLease,
  type Release,
  sharedMemoryOf,
} from '../../../../../../shared/processes/memory/memory-lease.mts';
import { taskMemoryMegabytes } from '../../../../../../shared/processes/memory/available-memory.mts';
import { sharedTypedServer } from '../../../../../../shared/engine/typed-server/typed-server.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';

const FILES_PER_SESSION = 500;
const MEGABYTES_PER_SESSION = 1536;
const LINT_MEGABYTES_PER_FILE = 0.4;

type Sessions = { readonly count: number; readonly release: Release };

type Asked = {
  readonly fileCount: number;
  readonly memory: KeptLease | undefined;
  readonly atMost: number;
  readonly admitted: number;
};

/**
 * How many compilers the engine may put on the typed rules of one project. The memory the step was
 * admitted with covers what the runner and the engine do not need of it, since the step's other tools do not run
 * meanwhile, and at least one compiler. Each further one takes memory that is free in the ledger right now, and
 * none waits for it.
 */
export async function leasedSessions({
  fileCount,
  memory,
  atMost,
  admitted,
}: Asked): Promise<Sessions> {
  const wanted = Math.min(atMost, Math.floor(fileCount / FILES_PER_SESSION));
  const spare = admitted - fileCount * LINT_MEGABYTES_PER_FILE;
  const covered = Math.max(1, Math.min(wanted, Math.floor(spare / MEGABYTES_PER_SESSION)));
  const leases: Release[] = [];
  const missing = Array.from(
    { length: Math.max(0, wanted - covered) },
    () => MEGABYTES_PER_SESSION,
  );
  for (const megabytes of missing) {
    const lease = await memory?.tryAcquireKept(megabytes);
    if (lease === undefined) {
      break;
    }
    leases.push(lease);
  }
  return {
    count: covered + leases.length,
    release: () => {
      for (const lease of leases) {
        lease();
      }
    },
  };
}

type Lint = { readonly environment: Environment; readonly fileCount: number };

/**
 * Runs the engine with the arguments that say which compilers answer its typed rules: the typed server that the
 * packages of one run share, or the engine's own, whose memory stays leased until the engine ends.
 */
export async function withTypedSessions<Result>(
  { environment, fileCount }: Lint,
  run: (compilers: readonly string[]) => Result,
): Promise<Result> {
  const server = sharedTypedServer(environment);
  if (server !== undefined) {
    return run(['--server', server]);
  }
  const { count, release } = await leasedSessions({
    fileCount,
    memory: sharedMemoryOf(environment),
    atMost: resolveMaxParallel(environment),
    admitted: taskMemoryMegabytes(environment),
  });
  try {
    return run(count === 1 ? [] : ['--typed-sessions', String(count)]);
  } finally {
    release();
  }
}
