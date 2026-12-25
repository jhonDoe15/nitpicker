import { chmodSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import type { ChildProcess } from 'node:child_process';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { READY, SOCKET } from '../../config/host-files.mts';
import { exchange } from '../host-connect.mts';
import { pidOf, spawnFakeHost } from './test-support/fake-host.mts';

const NOW = Date.UTC(2020, 0, 1);
const KEY = 'tools';
const WIRE = pathToFileURL(path.join(import.meta.dirname, '../wire/host-wire.mts')).href;

let liveHost: ChildProcess;

const roots: string[] = [];

function temporary(): string {
  const root = mkdtempSync(path.join('/tmp', 'nph-'));
  roots.push(root);
  return root;
}

function serverSource(pid: number): string {
  return `
import { createServer } from 'node:net';
import { writeFileSync } from 'node:fs';
import { encode } from '${WIRE}';
const [dir, key] = process.argv.slice(-3);
const server = createServer((socket) => {
  socket.on('data', () => {
    if (process.env.FAKE_MODE === 'answer') {
      socket.write(encode(['started']));
      socket.write(encode(['0', 'out', 'err']));
    } else {
      socket.end();
    }
    server.close();
  });
});
server.listen(dir + '/' + key + '${SOCKET}', () => {
  writeFileSync(dir + '/' + key + '${READY}', '${String(pid)}');
});
`;
}

function fakeJava(root: string, guard: string): string {
  const script = path.join(root, 'host.mjs');
  const java = path.join(root, 'java');
  writeFileSync(script, serverSource(pidOf(liveHost)));
  writeFileSync(java, `#!/bin/sh\n${guard}\nexec "${process.execPath}" "${script}" "$@"\n`);
  chmodSync(java, 0o755);
  return java;
}

function jobIn(root: string, java: string) {
  const timeoutMs = 20_000;
  return {
    dir: root,
    key: KEY,
    launch: { java, jvmArgs: [], classpath: '/none', owner: 0, maxHosts: 4, cwd: root },
    request: ['run'],
    timeoutMs,
    waitWhenBusy: false,
    endsAt: NOW + timeoutMs,
  };
}

beforeEach(async () => {
  liveHost = await spawnFakeHost();
  vi.useFakeTimers({ toFake: ['Date'], shouldAdvanceTime: true });
  vi.setSystemTime(NOW);
});

afterEach(() => {
  liveHost.kill('SIGKILL');
  vi.useRealTimers();
  vi.unstubAllEnvs();
});

afterAll(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('exchange', () => {
  it('returns the answer of a host that replies', async () => {
    vi.stubEnv('FAKE_MODE', 'answer');
    const root = temporary();

    expect(await exchange(jobIn(root, fakeJava(root, '')))).toEqual({
      kind: 'result',
      status: 0,
      stdout: 'out',
      stderr: 'err',
    });
  });

  it('starts another host after a stale one and reports the failure of that start', async () => {
    vi.stubEnv('FAKE_MODE', 'stale');
    const root = temporary();
    const guard = `if [ -e "${root}/started" ]; then exit 1; fi; touch "${root}/started"`;

    expect(await exchange(jobIn(root, fakeJava(root, guard)))).toEqual({
      kind: 'unavailable',
      reason: 'the host did not start',
    });
  });

  it('gives up when a second host is stale too', async () => {
    vi.stubEnv('FAKE_MODE', 'stale');
    const root = temporary();

    expect(await exchange(jobIn(root, fakeJava(root, '')))).toEqual({
      kind: 'unavailable',
      reason: 'the host did not answer',
    });
  });
});
