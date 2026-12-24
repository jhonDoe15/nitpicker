import { resolveMaxParallel } from '../../../../../../shared/processes/machine-capacity.mts';
import {
  type ImmediateLease,
  type Release,
  sharedMemoryOf,
} from '../../../../../../shared/processes/memory/memory-lease.mts';
import { sharedTypedServer } from '../../../../../../shared/engine/typed-server/typed-server.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';

const FILES_PER_SESSION = 500;
const MEGABYTES_PER_SESSION = 1536;

type Sessions = { readonly count: number; readonly release: Release };

type Asked = {
  readonly fileCount: number;
  readonly memory: ImmediateLease | undefined;
  readonly atMost: number;
};

function keptUntilTheEngineEnds(): void {
  return undefined;
}

/**
 * How many compilers the engine may put on the typed rules of one project. The first runs on the memory the
 * step was admitted with; each further one takes memory that is free right now, and none waits for it. Without
 * a ledger nothing says what is free, so there is one.
 */
export async function leasedSessions({ fileCount, memory, atMost }: Asked): Promise<Sessions> {
  const wanted = Math.min(atMost, Math.floor(fileCount / FILES_PER_SESSION));
  const leases: Release[] = [];
  while (memory !== undefined && leases.length + 1 < wanted) {
    const lease = await memory.tryAcquire(MEGABYTES_PER_SESSION, keptUntilTheEngineEnds);
    if (lease === undefined) {
      break;
    }
    leases.push(lease);
  }
  return {
    count: leases.length + 1,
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
  });
  try {
    return run(count === 1 ? [] : ['--typed-sessions', String(count)]);
  } finally {
    release();
  }
}
