import { existsSync, readdirSync } from 'node:fs';
import { availableMemory } from '../../../../../shared/processes/memory/available-memory.mts';
import {
  BUSY,
  READY,
  hostFile,
  hostPid,
  isHostProcess,
  isLeased,
  readyAge,
  stopHost,
} from '../config/host-files.mts';
import { pooledSlots } from './host-polling.mts';

const LEAST_FREE_BYTES = 2 * 1024 ** 3;

type EvictionJob = {
  readonly dir: string;
  readonly key: string;
  readonly launch: { readonly maxHosts: number };
};

function liveHosts(job: EvictionJob): string[] {
  return readdirSync(job.dir)
    .filter((name) => name.endsWith(READY))
    .map((name) => name.slice(0, -READY.length))
    .filter((key) => key !== job.key && isHostProcess(hostPid(job.dir, key)));
}

export function shortOfMemory(available = availableMemory()): boolean {
  return available !== undefined && available < LEAST_FREE_BYTES;
}

export function evictIdle(job: EvictionJob, short = shortOfMemory()): void {
  const hosts = liveHosts(job);
  const idle = hosts
    .filter((key) => !(existsSync(hostFile(job.dir, key, BUSY)) || isLeased(job.dir, key)))
    .toSorted((left, right) => readyAge(job.dir, left) - readyAge(job.dir, right));
  const limit = short ? Math.min(job.launch.maxHosts, hosts.length) : job.launch.maxHosts;
  let live = hosts.length;
  for (const key of idle) {
    if (live < limit) {
      return;
    }
    stopHost(job.dir, key);
    live -= 1;
  }
}

export function affordableSlots(maxHosts: number, short = shortOfMemory()): number {
  return short ? 1 : pooledSlots(maxHosts);
}
