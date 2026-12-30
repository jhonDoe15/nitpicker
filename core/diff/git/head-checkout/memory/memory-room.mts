import { accessSync, constants, readFileSync, statfsSync } from 'node:fs';
import { MEMORY_FOLDER } from '../../../../tooling/cache-folder/snapshot-worktree.mts';
import { availableMemory } from '../../../../../shared/processes/memory/available-memory.mts';
import { admissionMemoryMegabytes } from '../../../../../shared/processes/memory/node-heap.mts';
import { attempt, valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import { runGit } from '../../repository/command.mts';

const MIB = 1024 ** 2;
const PAGE_BYTES = 4096;
const SPARE = 2;
const LEAST_FREE_BYTES = 256 * MIB;
const LEAST_SHARE = 2;
const TREE_ENTRY = /^\d+ blob \S+ +(\d+)\t/u;

type FreeSpace = { readonly bytes: number; readonly files: number };

/** What decides whether a checkout fits in memory, apart from the checkout itself. */
export type MemoryHost = {
  readonly platform: NodeJS.Platform;
  readonly mounts: () => string;
  readonly free: () => FreeSpace;
  readonly canWrite: () => boolean;
  readonly available: () => number | undefined;
  readonly admitted: () => number;
};

/** The pages that the files of a commit fill, and how many files they are. */
export type TreeSize = { readonly bytes: number; readonly files: number };

function freeSpace(): FreeSpace {
  const { bavail, bsize, ffree } = statfsSync(MEMORY_FOLDER);
  return { bytes: bavail * bsize, files: ffree };
}

const THIS_HOST: MemoryHost = {
  platform: process.platform,
  mounts: () => readFileSync('/proc/self/mounts', 'utf8'),
  free: freeSpace,
  canWrite: () =>
    attempt(() => {
      accessSync(MEMORY_FOLDER, constants.W_OK);
    }).ok,
  available: availableMemory,
  admitted: admissionMemoryMegabytes,
};

function megabytes(bytes: number): string {
  return `${String(Math.ceil(bytes / MIB))} MB`;
}

function mountRefusal(mounts: string): string | undefined {
  const [, , kind, options = ''] =
    mounts
      .split('\n')
      .map((line) => line.split(' '))
      .find(([, folder]) => folder === MEMORY_FOLDER) ?? [];
  if (kind !== 'tmpfs') {
    return `${MEMORY_FOLDER} is not in memory`;
  }
  return options.split(',').includes('noexec')
    ? `${MEMORY_FOLDER} is mounted noexec, and a tool may start a program of the project`
    : undefined;
}

/** Why no checkout goes into memory on this machine, `undefined` when one may. */
export function hostRefusal(host: MemoryHost = THIS_HOST): string | undefined {
  if (host.platform !== 'linux') {
    return 'only Linux has a folder in memory';
  }
  const refusal = mountRefusal(valueOr(host.mounts, ''));
  if (refusal !== undefined) {
    return refusal;
  }
  if (!host.canWrite()) {
    return `${MEMORY_FOLDER} is not writable`;
  }
  const { bytes } = host.free();
  return bytes < LEAST_FREE_BYTES
    ? `${MEMORY_FOLDER} has ${megabytes(bytes)} free, less than ${megabytes(LEAST_FREE_BYTES)}`
    : undefined;
}

export function treeSize(repositoryRoot: string, commitSha: string): TreeSize {
  const sizes = runGit(repositoryRoot, ['ls-tree', '-r', '-l', '-z', commitSha])
    .split('\0')
    .filter((entry) => entry !== '')
    .map((entry) => Number(TREE_ENTRY.exec(entry)?.[1] ?? 0));
  return {
    bytes: sizes.reduce((total, size) => total + Math.ceil(size / PAGE_BYTES) * PAGE_BYTES, 0),
    files: sizes.length,
  };
}

/** Why this checkout does not go into memory, `undefined` when it fits with room for what the tools add. */
export function sizeRefusal(size: TreeSize, host: MemoryHost = THIS_HOST): string | undefined {
  const free = host.free();
  const wanted = size.bytes * SPARE;
  if (free.bytes < wanted || (free.files > 0 && free.files < size.files * SPARE)) {
    return `${MEMORY_FOLDER} has ${megabytes(free.bytes)} free for a checkout of ${megabytes(size.bytes)}`;
  }
  const available = host.available();
  const kept = (host.admitted() / LEAST_SHARE) * MIB;
  return available !== undefined && available - size.bytes < kept
    ? `${megabytes(available)} of memory are free, and the checks need ${megabytes(kept)} beside a checkout of ${megabytes(size.bytes)}`
    : undefined;
}

/** The megabytes that a checkout of this size takes from the run. */
export function heldMegabytes({ bytes }: TreeSize): number {
  return Math.ceil(bytes / MIB);
}
