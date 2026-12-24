import { existsSync, readdirSync } from 'node:fs';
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

export function evictIdle(job: EvictionJob): void {
  const hosts = liveHosts(job);
  const idle = hosts
    .filter((key) => !(existsSync(hostFile(job.dir, key, BUSY)) || isLeased(job.dir, key)))
    .toSorted((left, right) => readyAge(job.dir, left) - readyAge(job.dir, right));
  let live = hosts.length;
  for (const key of idle) {
    if (live < job.launch.maxHosts) {
      return;
    }
    stopHost(job.dir, key);
    live -= 1;
  }
}
