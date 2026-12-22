import { existsSync, readdirSync } from 'node:fs';
import {
  BUSY,
  READY,
  forgetHost,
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
  const keys = readdirSync(job.dir)
    .filter((name) => name.endsWith(READY))
    .map((name) => name.slice(0, -READY.length));
  const live = keys.filter((key) => isHostProcess(hostPid(job.dir, key)));
  const liveKeys = new Set(live);
  for (const key of keys.filter((candidate) => !liveKeys.has(candidate))) {
    forgetHost(job.dir, key);
  }
  return live.filter((key) => key !== job.key);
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
