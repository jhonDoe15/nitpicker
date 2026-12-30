import { resolveMaxParallel } from '../../../../../../shared/processes/machine-capacity.mts';
import {
  type KeptLease,
  type Release,
  sharedMemoryOf,
} from '../../../../../../shared/processes/memory/memory-lease.mts';
import { taskMemoryMegabytes } from '../../../../../../shared/processes/memory/available-memory.mts';
import { sharedTypedServer } from '../../../../../../shared/engine/typed-server/typed-server.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { countListedFiles } from '../../../../../../shared/project-files/project-files.mts';
import { readLayout } from '../../../../preset/head-policy.mts';
import { configuredCompiler } from '../../../typed-engine/compiler-binary.mts';
import { isTypeScriptFile } from '../../plan/early/early-types.mts';

const FILES_PER_SESSION = 500;

type SessionSizes = {
  readonly first: number;
  readonly lintPerFile: number;
  readonly further: number;
};

export const OWN_PROGRAM: SessionSizes = { first: 1536, lintPerFile: 0.4, further: 1536 };
export const SHARED_FILES: SessionSizes = { first: 1300, lintPerFile: 0.13, further: 400 };

type Sessions = { readonly count: number; readonly release: Release };

type Asked = {
  readonly fileCount: number;
  readonly memory: KeptLease | undefined;
  readonly atMost: number;
  readonly admitted: number;
  readonly sizes: SessionSizes;
};

function sessionSizes(environment: Environment): SessionSizes {
  return configuredCompiler(environment) === 'tsrs' ? SHARED_FILES : OWN_PROGRAM;
}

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
  sizes,
}: Asked): Promise<Sessions> {
  const wanted = Math.min(atMost, Math.floor(fileCount / FILES_PER_SESSION));
  const spare = admitted - sizes.first - fileCount * sizes.lintPerFile;
  const covered = Math.max(1, Math.min(wanted, 1 + Math.floor(spare / sizes.further)));
  const leases: Release[] = [];
  const missing = Array.from({ length: Math.max(0, wanted - covered) }, () => sizes.further);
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

/**
 * The TypeScript files of a project that its policy does not exclude, as the memory estimate of the lint step
 * counts them, for an engine that starts before the lint knows its files.
 */
export function typescriptFileCount(projectRoot: string, environment: Environment): number {
  const { isExcluded } = readLayout(environment);
  return (
    countListedFiles(
      projectRoot,
      (name, relative) => isTypeScriptFile(name) && !isExcluded(relative),
    ) ?? 0
  );
}

type Lint = { readonly environment: Environment; readonly fileCount: number };

/**
 * Runs the engine with the arguments that say which compilers answer its typed rules: the typed server that the
 * packages of one run share, or the engine's own, whose memory stays leased until the engine ends.
 */
export async function withTypedSessions<Result>(
  { environment, fileCount }: Lint,
  run: (compilers: readonly string[]) => Result | Promise<Result>,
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
    sizes: sessionSizes(environment),
  });
  try {
    return await run(count === 1 ? [] : ['--typed-sessions', String(count)]);
  } finally {
    release();
  }
}
