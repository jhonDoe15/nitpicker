import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import { createServer } from 'node:net';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { encode } from '../wire/host-wire.mts';
import { READY, SOCKET } from '../../config/host-files.mts';

const LIVE_PID = 4_000_000;
const DEAD_PID = 4_000_001;
const KEY = 'tools';
const STALE_SECONDS = 1000;

vi.mock('../../config/host-files.mts', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../config/host-files.mts')>()),
  isHostProcess: (pid: number | undefined) => pid === LIVE_PID,
}));

const { converseWhenFree, ensureHost } = await import('../host-connect.mts');

const roots: string[] = [];
const answers: string[] = [];
const served: string[] = [];

function temporary(): string {
  const root = mkdtempSync(path.join('/tmp', 'nph-'));
  roots.push(root);
  return root;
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
    launch: { java, jvmArgs: [], classpath: '/none', owner: 0, maxHosts: 4 },
    request: ['run'],
    timeoutMs,
    waitWhenBusy: false,
    endsAt: Date.now() + timeoutMs,
  };
}

function readyFile(directory: string, pid: number): string {
  const file = path.join(directory, `${KEY}${READY}`);
  writeFileSync(file, String(pid));
  return file;
}

const dir = temporary();
readyFile(dir, LIVE_PID);
const server = createServer((socket) => {
  socket.on('data', () => {
    const answer = answers.shift() ?? 'busy';
    served.push(answer);
    socket.write(answer === 'busy' ? encode(['busy']) : encode(['started']));
    if (answer !== 'busy') socket.write(encode(['0', 'out', 'err']));
  });
});

beforeAll(async () => {
  await new Promise<void>((resolve) => server.listen(path.join(dir, `${KEY}${SOCKET}`), resolve));
});

afterAll(() => {
  server.close();
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

beforeEach(() => {
  answers.length = 0;
  served.length = 0;
});

afterEach(() => {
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
    ['the other starter leaves no host behind', undefined, false],
    ['the host it left is not a running one', DEAD_PID, false],
    ['the host it left is running', LIVE_PID, true],
  ])('waits for another starter: %s', async (_name, pid, expected) => {
    const root = temporary();
    const lock = path.join(root, `${KEY}.lock`);
    mkdirSync(lock);
    setTimeout(() => {
      if (pid !== undefined) readyFile(root, pid);
      rmSync(lock, { recursive: true });
    }, 80);

    expect(await ensureHost(jobIn(root))).toBe(expected);
  });

  it('removes a lock that has been held for too long and reports no host', async () => {
    const root = temporary();
    const lock = path.join(root, `${KEY}.lock`);
    mkdirSync(lock);
    utimesSync(lock, Date.now() / 1000 - STALE_SECONDS, Date.now() / 1000 - STALE_SECONDS);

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
    const job = { ...jobIn(dir), waitWhenBusy: true, timeoutMs, endsAt: Date.now() + timeoutMs };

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
