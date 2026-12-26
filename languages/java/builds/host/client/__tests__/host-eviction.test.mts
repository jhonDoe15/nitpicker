import type { ChildProcess } from 'node:child_process';
import { mkdtempSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { BUSY, READY } from '../../config/host-files.mts';
import { affordableSlots, evictIdle, shortOfMemory } from '../host-eviction.mts';
import { pooledSlots } from '../host-polling.mts';
import { pidOf, spawnFakeHost } from './test-support/fake-host.mts';

const DEAD_PID = 4_000_001;

type Host = { readonly alive: boolean; readonly age: number };

let children: ChildProcess[];
let roots: string[];

beforeEach(() => {
  children = [];
  roots = [];
});

afterEach(() => {
  for (const child of children) child.kill('SIGKILL');
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

async function hostsWith(hosts: Readonly<Record<string, Host>>): Promise<string> {
  const dir = mkdtempSync(path.join(tmpdir(), 'nitpicker-eviction-'));
  roots.push(dir);
  for (const [key, { alive, age }] of Object.entries(hosts)) {
    const child = alive ? await spawnFakeHost() : undefined;
    if (child) children.push(child);
    const file = path.join(dir, `${key}${READY}`);
    writeFileSync(file, String(child ? pidOf(child) : DEAD_PID));
    utimesSync(file, age, age);
  }
  return dir;
}

function launch(dir: string, maxHosts: number) {
  return { dir, key: 'self', launch: { maxHosts } };
}

describe('evictIdle', () => {
  it('stops the oldest idle hosts until the live ones fit, leaving busy, leased and dead ones', async () => {
    const dir = await hostsWith({
      old: { alive: true, age: 10 },
      newer: { alive: true, age: 20 },
      working: { alive: true, age: 5 },
      leased: { alive: true, age: 6 },
      self: { alive: true, age: 1 },
      gone: { alive: false, age: 2 },
    });
    writeFileSync(path.join(dir, `working${BUSY}`), '');
    writeFileSync(path.join(dir, `leased.lease-${String(process.pid)}`), '');

    evictIdle(launch(dir, 4), false);

    expect(readdirSync(dir).toSorted()).toEqual([
      `gone${READY}`,
      `leased.lease-${String(process.pid)}`,
      `leased${READY}`,
      `newer${READY}`,
      `self${READY}`,
      `working${BUSY}`,
      `working${READY}`,
    ]);
  });

  it('stops every idle host when none of the live ones may stay', async () => {
    const dir = await hostsWith({
      first: { alive: true, age: 10 },
      second: { alive: true, age: 20 },
    });

    evictIdle(launch(dir, 1), false);

    expect(readdirSync(dir)).toEqual([]);
  });
});

describe('a machine short of memory', () => {
  it('is one with less than 2 GiB still free, and never one that cannot tell', () => {
    const gib = 1024 ** 3;

    expect([shortOfMemory(gib), shortOfMemory(3 * gib), shortOfMemory(undefined)]).toEqual([
      true,
      false,
      false,
    ]);
  });

  it('gets a new host in place of the oldest idle one, not beside it', async () => {
    const dir = await hostsWith({
      old: { alive: true, age: 10 },
      newer: { alive: true, age: 20 },
    });

    evictIdle(launch(dir, 14), true);

    expect(readdirSync(dir)).toEqual([`newer${READY}`]);
  });

  it('keeps a pooled tool to one host', () => {
    expect([affordableSlots(14, true), affordableSlots(14, false)]).toEqual([1, pooledSlots(14)]);
  });
});
