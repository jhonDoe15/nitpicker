import { readFileSync } from 'node:fs';
import { freemem, totalmem } from 'node:os';
import path from 'node:path';
import { valueOr } from '../../values/attempt/attempt.mts';
import { memoized } from '../../values/caching/memoized.mts';
import { machineMemory } from '../machine-capacity.mts';
import { admissionMemoryMegabytes } from './node-heap.mts';

type ReadText = (file: string) => string | undefined;

type Host = {
  readonly platform: NodeJS.Platform;
  readonly physical: number;
  readonly free: number;
  readonly read: ReadText;
};

const MIB = 1024 ** 2;
const LEAST_SHARE = 2;
const CGROUPS = [
  {
    controller: '',
    root: '/sys/fs/cgroup',
    limits: ['memory.max', 'memory.high'],
    used: 'memory.current',
    reclaimable: 'inactive_file',
  },
  {
    controller: 'memory',
    root: '/sys/fs/cgroup/memory',
    limits: ['memory.limit_in_bytes'],
    used: 'memory.usage_in_bytes',
    reclaimable: 'total_inactive_file',
  },
];

function readText(file: string): string | undefined {
  return valueOr(() => readFileSync(file, 'utf8').trim(), undefined);
}

function ownPath(controller: string, read: ReadText): string {
  for (const line of (read('/proc/self/cgroup') ?? '').split(/\r?\n/u)) {
    const [, controllers, ...rest] = line.split(':');
    if (controllers?.split(',').includes(controller) === true) {
      return rest.join(':');
    }
  }
  return '/';
}

function folders(root: string, own: string): readonly string[] {
  const names = own.split('/').filter((name) => name !== '');
  return Array.from({ length: names.length + 1 }, (_, depth) =>
    path.posix.join(root, ...names.slice(0, depth)),
  );
}

function reclaimableBytes(statistics: string | undefined, name: string): number {
  const prefix = `${name} `;
  const line = (statistics ?? '').split(/\r?\n/u).find((each) => each.startsWith(prefix));
  return Number(line?.slice(prefix.length) ?? 0);
}

type Cgroup = (typeof CGROUPS)[number];

function roomIn(folder: string, cgroup: Cgroup, { physical, read }: Host): number | undefined {
  const bounds = cgroup.limits
    .map((limit) => Number(read(`${folder}/${limit}`)))
    .filter((bound) => bound > 0 && bound < physical);
  const use = Number(read(`${folder}/${cgroup.used}`));
  if (bounds.length === 0 || Number.isNaN(use)) {
    return undefined;
  }
  const reused = reclaimableBytes(read(`${folder}/memory.stat`), cgroup.reclaimable);
  return Math.max(0, Math.min(...bounds) - use + reused);
}

function containerRoom(host: Host): number {
  const rooms = CGROUPS.flatMap((cgroup) =>
    folders(cgroup.root, ownPath(cgroup.controller, host.read)).flatMap(
      (folder) => roomIn(folder, cgroup, host) ?? [],
    ),
  );
  return Math.min(host.free, ...rooms);
}

/**
 * The memory a new process can still get, inside the container's limit on Linux. Unknown on macOS,
 * where the free memory leaves out what the system gives back on demand.
 */
export function availableMemory(
  host: Host = {
    platform: process.platform,
    physical: totalmem(),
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
  return containerRoom(host);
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
export function runMemoryMegabytes(measure: () => number | undefined = availableMemory): number {
  return sizedOnce(measure);
}

/**
 * The most the shared typed server reserves: half of the run's ledger, raised to what its compiler
 * may use when a lowered ledger would hide that, never above half of the whole ledger.
 */
export function serverLeaseCap(
  floor: number,
  run: number = runMemoryMegabytes(),
  whole: number = admissionMemoryMegabytes(),
): number {
  return Math.max(Math.floor(run / LEAST_SHARE), Math.min(floor, Math.floor(whole / LEAST_SHARE)));
}
