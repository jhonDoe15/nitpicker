import { freemem, totalmem } from 'node:os';
import path from 'node:path';
import { memoized } from '../../values/caching/memoized.mts';
import { machineMemory } from '../machine-capacity.mts';
import { readText } from './memory-kills.mts';
import { admissionMemoryMegabytes } from './node-heap.mts';

type ReadText = (file: string) => string | undefined;
type Environment = Readonly<Record<string, string | undefined>>;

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

function smallest(first: number, rest: readonly number[]): number {
  return rest.reduce((least, each) => Math.min(least, each), first);
}

function numberIn(read: ReadText, file: string): number {
  return Number.parseInt(read(file) ?? '', 10);
}

function roomIn(folder: string, cgroup: Cgroup, { physical, read }: Host): number | undefined {
  const [bound, ...others] = cgroup.limits
    .map((limit) => numberIn(read, `${folder}/${limit}`))
    .filter((each) => each > 0 && each < physical);
  const use = numberIn(read, `${folder}/${cgroup.used}`);
  if (bound === undefined || Number.isNaN(use)) {
    return undefined;
  }
  const reused = reclaimableBytes(read(`${folder}/memory.stat`), cgroup.reclaimable);
  return Math.max(0, smallest(bound, others) - use + reused);
}

function containerRoom(host: Host): number {
  const rooms = CGROUPS.flatMap((cgroup) =>
    folders(cgroup.root, ownPath(cgroup.controller, host.read)).flatMap(
      (folder) => roomIn(folder, cgroup, host) ?? [],
    ),
  );
  return smallest(host.free, rooms);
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

const RUN_MEMORY_VARIABLE = 'NITPICKER_RUN_MEMORY_MB';
export const TASK_MEMORY_VARIABLE = 'NITPICKER_TASK_MEMORY_MB';

function handedMegabytes(
  environment: Environment,
  variable: string = RUN_MEMORY_VARIABLE,
): number | undefined {
  const value = Number.parseInt(environment[variable] ?? '', 10);
  return value > 0 ? value : undefined;
}

/** The part of the ledger that is held for this analyzer and its children while it runs. */
export function taskMemoryMegabytes(environment: Environment): number {
  return handedMegabytes(environment, TASK_MEMORY_VARIABLE) ?? 0;
}

/** The ledger of this run: the one handed down, else sized once, before the run holds memory itself. */
export function runMemoryMegabytes(
  measure: () => number | undefined = availableMemory,
  environment: Environment = process.env,
): number {
  const handed = handedMegabytes(environment);
  if (handed === undefined) {
    return sizedOnce(measure);
  }
  const whole = admissionMemoryMegabytes();
  return Math.min(whole, Math.max(Math.floor(whole / LEAST_SHARE), handed));
}

export function runMemoryEnvironment(
  environment: Environment,
  measure: () => number | undefined = availableMemory,
): Record<string, string> {
  return { [RUN_MEMORY_VARIABLE]: String(runMemoryMegabytes(measure, environment)) };
}

/** The ledger with `megabytes` less, for what the run itself keeps in memory until it ends. */
export function reducedRunMemory(
  environment: Environment,
  megabytes: number,
): Record<string, string> {
  return {
    [RUN_MEMORY_VARIABLE]: String(
      Math.max(1, runMemoryMegabytes(availableMemory, environment) - megabytes),
    ),
  };
}

/** The part of the machine a run may plan with: 1 when no run handed one down, and never below half. */
export function runMemoryShare(
  environment: Environment = process.env,
  total: number = machineMemory(),
): number {
  const handed = handedMegabytes(environment);
  if (handed === undefined) {
    return 1;
  }
  return Math.min(1, Math.max(1 / LEAST_SHARE, handed / admissionMemoryMegabytes(total)));
}

/** The memory Java tool JVMs are sized from: the machine's, less what others held when the run started. */
export function plannedMemory(
  environment: Environment = process.env,
  total: number = machineMemory(),
): number {
  return Math.floor(total * runMemoryShare(environment, total));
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
