import { lstatSync } from 'node:fs';
import path from 'node:path';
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
const BYTES_PER_MEGABYTE = 1024 * 1024;

type SessionSizes = {
  readonly first: number;
  readonly lintPerFile: number;
  readonly lintPerSourceMegabyte: number;
  readonly further: number;
};

export const OWN_PROGRAM: SessionSizes = {
  first: 1536,
  lintPerFile: 0.4,
  lintPerSourceMegabyte: 0,
  further: 1536,
};
export const SHARED_FILES: SessionSizes = {
  first: 1300,
  lintPerFile: 0.13,
  lintPerSourceMegabyte: 30,
  further: 400,
};

export type Linted = { readonly fileCount: number; readonly sourceMegabytes: number };

type Sessions = { readonly count: number; readonly release: Release };

type Asked = Linted & {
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
 * meanwhile, and at least one compiler. Each further one, after what the first one needs beyond the step's memory,
 * takes memory that is free in the ledger right now, and none waits for it.
 */
export async function leasedSessions({
  fileCount,
  sourceMegabytes,
  memory,
  atMost,
  admitted,
  sizes,
}: Asked): Promise<Sessions> {
  const wanted = Math.max(1, Math.min(atMost, Math.floor(fileCount / FILES_PER_SESSION)));
  const first =
    sizes.first +
    Math.max(fileCount * sizes.lintPerFile, sourceMegabytes * sizes.lintPerSourceMegabyte);
  const spare = admitted - first;
  const covered = Math.max(1, Math.min(wanted, 1 + Math.floor(spare / sizes.further)));
  const missing = Array.from({ length: wanted - covered }, () => sizes.further);
  const shortfall = wanted > 1 && spare < 0 && admitted > 0 ? [Math.ceil(-spare)] : [];
  const leases: Release[] = [];
  for (const megabytes of [...shortfall, ...missing]) {
    const lease = await memory?.tryAcquireKept(megabytes);
    if (lease === undefined) {
      break;
    }
    leases.push(lease);
  }
  return {
    count: covered + Math.max(0, leases.length - shortfall.length),
    release: () => {
      for (const lease of leases) {
        lease();
      }
    },
  };
}

function bytesOf(file: string): number {
  return lstatSync(file, { throwIfNoEntry: false })?.size ?? 0;
}

/**
 * The TypeScript files of a project that its policy does not exclude, as the memory estimate of the lint step
 * counts them, for an engine that starts before the lint knows its files.
 */
export function typescriptFiles(projectRoot: string, environment: Environment): Linted {
  const { isExcluded } = readLayout(environment);
  let bytes = 0;
  const count = countListedFiles(projectRoot, (name, relative) => {
    const isLinted = isTypeScriptFile(name) && !isExcluded(relative);
    bytes += isLinted ? bytesOf(path.resolve(projectRoot, relative)) : 0;
    return isLinted;
  });
  return { fileCount: count ?? 0, sourceMegabytes: bytes / BYTES_PER_MEGABYTE };
}

type Lint = { readonly environment: Environment; readonly linted: () => Linted };

/**
 * Runs the engine with the arguments that say which compilers answer its typed rules: the typed server that the
 * packages of one run share, or the engine's own, whose memory stays leased until the engine ends.
 */
export async function withTypedSessions<Result>(
  { environment, linted }: Lint,
  run: (compilers: readonly string[]) => Result | Promise<Result>,
): Promise<Result> {
  const server = sharedTypedServer(environment);
  if (server !== undefined) {
    return run(['--server', server]);
  }
  const { count, release } = await leasedSessions({
    ...linted(),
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
