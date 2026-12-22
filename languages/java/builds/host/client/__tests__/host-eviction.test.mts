import { mkdtempSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BUSY, forgetHost, READY } from '../../config/host-files.mts';

const LIVE_PID = 4_000_000;
const DEAD_PID = 4_000_001;
const stopped = vi.hoisted(() => [] as string[]);

vi.mock('../../config/host-files.mts', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../config/host-files.mts')>()),
  isHostProcess: (pid: number | undefined) => pid === LIVE_PID,
  stopHost: (directory: string, key: string) => {
    stopped.push(key);
    forgetHost(directory, key);
  },
}));

const { evictIdle } = await import('../host-eviction.mts');

const roots: string[] = [];

afterEach(() => {
  stopped.length = 0;
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function hostsWith(ready: Readonly<Record<string, { pid: number; age: number }>>): string {
  const dir = mkdtempSync(path.join(tmpdir(), 'nitpicker-eviction-'));
  roots.push(dir);
  for (const [key, { pid, age }] of Object.entries(ready)) {
    const file = path.join(dir, `${key}${READY}`);
    writeFileSync(file, String(pid));
    utimesSync(file, age, age);
  }
  return dir;
}

function launch(dir: string, maxHosts: number) {
  return { dir, key: 'self', launch: { maxHosts } };
}

describe('evictIdle', () => {
  it('stops the oldest idle hosts until the live ones fit, sparing busy, leased and other hosts', () => {
    const dir = hostsWith({
      old: { pid: LIVE_PID, age: 10 },
      newer: { pid: LIVE_PID, age: 20 },
      working: { pid: LIVE_PID, age: 5 },
      leased: { pid: LIVE_PID, age: 6 },
      self: { pid: LIVE_PID, age: 1 },
      gone: { pid: DEAD_PID, age: 2 },
    });
    writeFileSync(path.join(dir, `working${BUSY}`), '');
    writeFileSync(path.join(dir, `leased.lease-${String(process.pid)}`), '');

    evictIdle(launch(dir, 4));

    expect(stopped).toEqual(['old']);
    expect(readdirSync(dir).toSorted()).toEqual([
      `leased.lease-${String(process.pid)}`,
      `leased${READY}`,
      `newer${READY}`,
      `self${READY}`,
      `working${BUSY}`,
      `working${READY}`,
    ]);
  });

  it('stops every idle host when none of the live ones may stay', () => {
    const dir = hostsWith({
      first: { pid: LIVE_PID, age: 10 },
      second: { pid: LIVE_PID, age: 20 },
    });

    evictIdle(launch(dir, 1));

    expect(stopped).toEqual(['first', 'second']);
  });
});
