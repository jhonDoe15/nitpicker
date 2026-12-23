import { readFileSync } from 'node:fs';
import { freemem } from 'node:os';
import { valueOr } from '../../values/attempt/attempt.mts';
import { memoized } from '../../values/caching/memoized.mts';
import { machineMemory } from '../machine-capacity.mts';
import { admissionMemoryMegabytes } from './node-heap.mts';

type ReadText = (file: string) => string | undefined;

type Host = {
  readonly platform: NodeJS.Platform;
  readonly total: number;
  readonly free: number;
  readonly read: ReadText;
};

const MIB = 1024 ** 2;
const LEAST_SHARE = 2;
const CGROUPS = [
  {
    controller: '',
    root: '/sys/fs/cgroup',
    limit: 'memory.max',
    used: 'memory.current',
    reclaimable: 'inactive_file',
  },
  {
    controller: 'memory',
    root: '/sys/fs/cgroup/memory',
    limit: 'memory.limit_in_bytes',
    used: 'memory.usage_in_bytes',
    reclaimable: 'total_inactive_file',
  },
];

function readText(file: string): string | undefined {
  return valueOr(() => readFileSync(file, 'utf8').trim(), undefined);
}

function ownFolder(root: string, controller: string, read: ReadText): string {
  for (const line of (read('/proc/self/cgroup') ?? '').split(/\r?\n/u)) {
    const [, controllers, ...rest] = line.split(':');
    const own = rest.join(':');
    if (controllers?.split(',').includes(controller) === true && own !== '/') {
      return `${root}${own}`;
    }
  }
  return root;
}

function reclaimableBytes(statistics: string | undefined, name: string): number {
  const prefix = `${name} `;
  const line = (statistics ?? '').split(/\r?\n/u).find((each) => each.startsWith(prefix));
  return Number(line?.slice(prefix.length) ?? 0);
}

function containerRoom({ total, read }: Host): number | undefined {
  for (const { controller, root, limit, used, reclaimable } of CGROUPS) {
    for (const folder of [ownFolder(root, controller, read), root]) {
      const bound = Number(read(`${folder}/${limit}`));
      const use = Number(read(`${folder}/${used}`));
      if (bound > 0 && bound < total && use >= 0) {
        const reused = reclaimableBytes(read(`${folder}/memory.stat`), reclaimable);
        return Math.max(0, bound - use + reused);
      }
    }
  }
  return undefined;
}

/**
 * The memory a new process can still get, inside the container's limit on Linux. Unknown on macOS,
 * where the free memory leaves out what the system gives back on demand.
 */
export function availableMemory(
  host: Host = {
    platform: process.platform,
    total: machineMemory(),
    free: freemem(),
    read: readText,
  },
): number | undefined {
  if (host.platform === 'win32') {
    return host.free;
  }
  if (host.platform !== 'linux') {
    return undefined;
  }
  return Math.min(host.free, containerRoom(host) ?? host.free);
}

/**
 * The ledger of a run: what the whole machine would admit, lowered to what is available when other
 * programs hold memory, and never below half of it so that a busy moment does not serialise the run.
 */
export function ledgerMegabytes(total: number, available: number | undefined): number {
  const whole = admissionMemoryMegabytes(total);
  if (available === undefined) {
    return whole;
  }
  const least = Math.floor(whole / LEAST_SHARE);
  return Math.min(whole, Math.max(least, Math.floor(available / MIB)));
}

const sizedOnce = memoized((measure: () => number | undefined) =>
  ledgerMegabytes(machineMemory(), measure()),
);

/** The ledger sized once, when the run first needs it, so what the run itself holds is not counted. */
export function runMemoryMegabytes(): number {
  return sizedOnce(availableMemory);
}
