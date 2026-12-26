import type * as ChildProcesses from 'node:child_process';
import type * as FileSystem from 'node:fs';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import type { ChildProcess } from 'node:child_process';
import { createServer } from 'node:net';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { encode } from '../wire/host-wire.mts';
import { READY, SOCKET, hostFile, isAlive } from '../../config/host-files.mts';
import { ensureHost, exchange } from '../host-connect.mts';
import { pidOf, spawnFakeHost } from './test-support/fake-host.mts';

const KEY = 'tools';
const JAVA = '/none/java';
const NOW = Date.UTC(2020, 0, 1);
const TIMEOUT_MS = 20_000;
const calls = vi.hoisted(() => ({ beforeLock: vi.fn(), spawned: vi.fn() }));

vi.mock('node:fs', async (importOriginal) => {
  const original = await importOriginal<typeof FileSystem>();
  return {
    ...original,
    mkdirSync: (directory: string) => {
      calls.beforeLock();
      original.mkdirSync(directory);
    },
  };
});

vi.mock('node:child_process', async (importOriginal) => {
  const original = await importOriginal<typeof ChildProcesses>();
  return {
    ...original,
    spawn: (command: string, args: string[], options: ChildProcesses.SpawnOptions) => {
      calls.spawned(command);
      return original.spawn(command, args, options);
    },
  };
});

let root: string;
let first: ChildProcess;
let second: ChildProcess;

const server = createServer((socket) => {
  socket.on('data', () => {
    if (readFileSync(hostFile(root, KEY, READY), 'utf8') === String(pidOf(first))) {
      becomesReady(second);
      socket.end();
      return;
    }
    socket.write(encode(['started']));
    socket.write(encode(['0', 'out', 'err']));
  });
});

function job() {
  return {
    dir: root,
    key: KEY,
    launch: { java: JAVA, jvmArgs: [], classpath: '/none', owner: 0, maxHosts: 4, cwd: root },
    request: ['run'],
    timeoutMs: TIMEOUT_MS,
    waitWhenBusy: false,
    endsAt: NOW + TIMEOUT_MS,
  };
}

function becomesReady(host: ChildProcess): void {
  writeFileSync(hostFile(root, KEY, READY), String(pidOf(host)));
}

beforeAll(async () => {
  root = mkdtempSync(path.join('/tmp', 'nph-'));
  [first, second] = await Promise.all([spawnFakeHost(), spawnFakeHost()]);
  await new Promise<void>((resolve) => server.listen(hostFile(root, KEY, SOCKET), resolve));
});

afterAll(() => {
  for (const host of [first, second]) host.kill('SIGKILL');
  rmSync(root, { recursive: true, force: true });
  server.close();
});

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date'], now: NOW });
  rmSync(hostFile(root, KEY, READY), { force: true });
});

afterEach(() => {
  calls.beforeLock.mockReset();
  vi.useRealTimers();
});

describe('two starters of one host', () => {
  it('keep the host that the other one brought up just before this one took the lock', async () => {
    calls.beforeLock.mockImplementation(() => {
      becomesReady(first);
    });

    expect(await ensureHost(job())).toBe(true);
    expect(calls.spawned).not.toHaveBeenCalledWith(JAVA);
    expect(readFileSync(hostFile(root, KEY, READY), 'utf8')).toBe(String(pidOf(first)));
    expect(existsSync(hostFile(root, KEY, '.lock'))).toBe(false);
  });

  it('keep the host that replaced the one that went away during the call', async () => {
    becomesReady(first);

    expect(await exchange(job())).toEqual({
      kind: 'result',
      status: 0,
      stdout: 'out',
      stderr: 'err',
    });
    expect([first, second].map(({ pid }) => isAlive(pid))).toEqual([true, true]);
  });
});
