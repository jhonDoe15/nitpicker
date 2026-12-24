import type * as ChildProcess from 'node:child_process';
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { temporaryTrees } from '../../../../test-support/temporary-trees.mts';
import {
  HOST_CONFIG_FILE,
  HOST_MAIN_CLASS,
  type HostedTool,
  PLAIN_TOOL,
} from '../../config/host-config.mts';
import { READY, SOCKET } from '../../config/host-files.mts';
import { stopAllHosts } from '../../session/host-session.mts';
import { hostedRun } from '../host-client.mts';

const nodeStarts = vi.hoisted(() => ({ count: 0 }));

vi.mock('node:child_process', async (importOriginal) => {
  const actual = await importOriginal<typeof ChildProcess>();
  return {
    ...actual,
    spawnSync: (command: string, args: string[], options: object) => {
      nodeStarts.count += command === process.execPath ? 1 : 0;
      return actual.spawnSync(command, args, options);
    },
  };
});

const WIRE = pathToFileURL(path.join(import.meta.dirname, '../wire/host-wire.mts')).href;
const ALLOWED: Readonly<Record<string, HostedTool>> = { 'probe.Probe': PLAIN_TOOL };
const HOST_SOURCE = `
import { createServer } from 'node:net';
import { appendFileSync, writeFileSync } from 'node:fs';
import { encode } from '${WIRE}';
const [dir, key] = process.argv.slice(-3);
appendFileSync(dir + '/starts', process.env.PROBE_LABEL + '\\n');
createServer((socket) => {
  socket.on('data', (data) => {
    const text = data.toString('utf8');
    socket.write(encode(['started']));
    if (text.includes('die')) process.exit(1);
    if (text.includes('answer')) socket.write(encode(['0', 'pid ' + process.pid, '']));
  });
}).listen(dir + '/' + key + '${SOCKET}', () => {
  writeFileSync(dir + '/' + key + '${READY}', String(process.pid));
});
setTimeout(() => process.exit(0), 60000);
`;
const trees = temporaryTrees('nph-');
let hosts = '';
let java = '';

beforeEach(() => {
  nodeStarts.count = 0;
  vi.stubEnv('XDG_CACHE_HOME', trees.tree());
  vi.stubEnv('PROBE_LABEL', 'first');
  const root = trees.tree();
  hosts = path.join(root, 'hosts');
  mkdirSync(hosts, { mode: 0o700 });
  chmodSync(hosts, 0o700);
  writeFileSync(
    path.join(hosts, HOST_CONFIG_FILE),
    JSON.stringify({ owner: process.pid, classpath: '/none', maxHosts: 4 }),
  );
  vi.stubEnv('NITPICKER_TOOL_HOSTS', hosts);
  const script = path.join(root, 'host.mjs');
  writeFileSync(script, HOST_SOURCE);
  java = path.join(root, 'java');
  writeFileSync(
    java,
    `#!/bin/sh
case "$*" in *${HOST_MAIN_CLASS}*) exec "${process.execPath}" "${script}" "$@" ;; esac
echo 'openjdk version "21.0.1"' >&2
`,
  );
  chmodSync(java, 0o755);
});

afterEach(() => {
  stopAllHosts(hosts);
});

afterAll(() => {
  vi.unstubAllEnvs();
  trees.cleanup();
});

function call(argument: string, timeoutMs = 20_000) {
  return hostedRun(
    { java, mainClass: 'probe.Probe', args: [argument], cwd: tmpdir() },
    timeoutMs,
    ALLOWED,
  );
}

function hostStarts(): string {
  return readFileSync(path.join(hosts, 'starts'), 'utf8');
}

describe('a call to the shared tool JVM', () => {
  it('reuses the host and starts no Node process', () => {
    const first = call('answer');
    const second = call('answer');

    expect(first).toMatchObject({ status: 0, stdout: expect.stringMatching(/^pid \d+$/u) });
    expect(second).toEqual(first);
    expect(nodeStarts.count).toBe(0);
    expect(hostStarts()).toBe('first\n');
  });

  it('is a killed spawn when the host dies mid-call, and the next call gets a new host', () => {
    call('answer');
    const died = call('die');
    vi.stubEnv('PROBE_LABEL', 'second');

    expect([died?.status, died?.signal]).toEqual([null, 'SIGKILL']);
    expect(call('answer')?.status).toBe(0);
    expect(hostStarts()).toBe('first\nsecond\n');
  });

  it('is a timed out spawn when the host does not finish in time', () => {
    call('answer');
    const late = call('hang', 300);

    expect([late?.signal, fieldOf(late?.error, 'code')]).toEqual(['SIGTERM', 'ETIMEDOUT']);
    expect(call('answer')?.status).toBe(0);
  });
});
