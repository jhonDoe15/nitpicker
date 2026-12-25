import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import type { ChildProcess } from 'node:child_process';
import { createServer } from 'node:net';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { encode } from '../wire/host-wire.mts';
import { READY, SOCKET } from '../../config/host-files.mts';
import { converseWhenFree, ensureHost } from '../host-connect.mts';
import { pidOf, spawnFakeHost } from './test-support/fake-host.mts';

const DEAD_PID = 4_000_001;
const KEY = 'tools';
const STALE_SECONDS = 1000;
const NOW = Date.UTC(2020, 0, 1);
const MS_PER_SECOND = 1000;
const START_TIMEOUT_PASSED_MS = 61_000;
const CLOCK_JUMP_DELAY_MS = 80;

type Starter = 'none' | 'dead' | 'live';

let livePid: number;
let liveHost: ChildProcess;
let roots: string[];
let answers: string[];
let served: string[];

function temporary(): string {
  const root = mkdtempSync(path.join('/tmp', 'nph-'));
  roots.push(root);
  return root;
}

function pidFor(starter: Starter): number | undefined {
  if (starter === 'none') return undefined;
  return starter === 'live' ? livePid : DEAD_PID;
}

function fakeJava(body: string): string {
  const file = path.join(temporary(), 'java');
  writeFileSync(file, `#!/bin/sh\n${body}\n`);
  chmodSync(file, 0o755);
  return file;
}

function jobIn(directory: string, java = 'java') {
  const timeoutMs = 2000;
  return {
    dir: directory,
    key: KEY,
    launch: { java, jvmArgs: [], classpath: '/none', owner: 0, maxHosts: 4, cwd: directory },
    request: ['run'],
    timeoutMs,
    waitWhenBusy: false,
    endsAt: NOW + timeoutMs,
  };
}

function readyFile(directory: string, pid: number): string {
  const file = path.join(directory, `${KEY}${READY}`);
  writeFileSync(file, String(pid));
  return file;
}

let dir: string;

const server = createServer((socket) => {
  socket.on('data', () => {
    const answer = answers.shift() ?? 'busy';
    served.push(answer);
    socket.write(answer === 'busy' ? encode(['busy']) : encode(['started']));
    if (answer !== 'busy') socket.write(encode(['0', 'out', 'err']));
  });
});

beforeAll(async () => {
  roots = [];
  liveHost = await spawnFakeHost();
  livePid = pidOf(liveHost);
  dir = temporary();
  readyFile(dir, livePid);
  await new Promise<void>((resolve) => server.listen(path.join(dir, `${KEY}${SOCKET}`), resolve));
});

afterAll(() => {
  server.close();
  liveHost.kill('SIGKILL');
  for (const root of roots) rmSync(root, { recursive: true, force: true });
});

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['Date', 'performance'], shouldAdvanceTime: true });
  vi.setSystemTime(NOW);
  answers = [];
  served = [];
});

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllEnvs();
});

describe('ensureHost', () => {
  it('takes a running host as it is', async () => {
    expect(await ensureHost(jobIn(dir))).toBe(true);
  });

  it('forgets a dead host and starts a new one that reports ready, and frees the lock', async () => {
    const root = temporary();
    const stale = readyFile(root, DEAD_PID);
    vi.stubEnv('FAKE_READY', stale);

    expect(await ensureHost(jobIn(root, fakeJava('printf 1 > "$FAKE_READY"')))).toBe(true);
    expect(existsSync(path.join(root, `${KEY}.lock`))).toBe(false);
  });

  it('gives up when the host process ends before it reports ready', async () => {
    const root = temporary();

    expect(await ensureHost(jobIn(root, fakeJava('exit 1')))).toBe(false);
  });

  it.each([
    ['the other starter leaves no host behind', 'none', false],
    ['the host it left is not a running one', 'dead', false],
    ['the host it left is running', 'live', true],
  ] as const)('waits for another starter: %s', async (_name, starter, expected) => {
    const pid = pidFor(starter);
    const root = temporary();
    const lock = path.join(root, `${KEY}.lock`);
    mkdirSync(lock);
    setTimeout(() => {
      if (pid !== undefined) readyFile(root, pid);
      rmSync(lock, { recursive: true });
    }, 80);

    expect(await ensureHost(jobIn(root))).toBe(expected);
  });

  it('gives up on another starter that holds the lock past the start timeout', async () => {
    const root = temporary();
    mkdirSync(path.join(root, `${KEY}.lock`));
    setTimeout(() => {
      vi.advanceTimersByTime(START_TIMEOUT_PASSED_MS);
    }, CLOCK_JUMP_DELAY_MS);

    expect(await ensureHost(jobIn(root))).toBe(false);
  });

  it('removes a lock that has been held for too long and reports no host', async () => {
    const root = temporary();
    const lock = path.join(root, `${KEY}.lock`);
    mkdirSync(lock);
    utimesSync(lock, NOW / MS_PER_SECOND - STALE_SECONDS, NOW / MS_PER_SECOND - STALE_SECONDS);

    expect(await ensureHost(jobIn(root))).toBe(false);
    expect(existsSync(lock)).toBe(false);
  });
});

describe('converseWhenFree', () => {
  it('answers busy at once when the call does not wait', async () => {
    expect(await converseWhenFree(jobIn(dir))).toEqual({ kind: 'unavailable', reason: 'busy' });
    expect(served).toEqual(['busy']);
  });

  it('asks again while the host is busy and returns the result once it is free', async () => {
    answers.push('busy', 'busy', 'result');

    expect(await converseWhenFree({ ...jobIn(dir), waitWhenBusy: true })).toEqual({
      kind: 'result',
      status: 0,
      stdout: 'out',
      stderr: 'err',
    });
    expect(served).toEqual(['busy', 'busy', 'result']);
  });

  it('stops asking when half of the time is gone and the host is still busy', async () => {
    const timeoutMs = 200;
    const job = { ...jobIn(dir), waitWhenBusy: true, timeoutMs, endsAt: NOW + timeoutMs };

    expect(await converseWhenFree(job)).toEqual({ kind: 'unavailable', reason: 'busy' });
    expect(served.length).toBeGreaterThan(1);
  });

  it('does not wait for a host that did not start', async () => {
    const root = temporary();
    const job = { ...jobIn(root, fakeJava('exit 1')), waitWhenBusy: true };

    expect(await converseWhenFree(job)).toEqual({
      kind: 'unavailable',
      reason: 'the host did not start',
    });
  });
});
