import type * as ChildProcess from 'node:child_process';
import { chmodSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, parseJson, textOf, textsOf } from '../../../../../../shared/values/readers.mts';
import { HOST_CONFIG_FILE, type HostedTool, PLAIN_TOOL } from '../../config/host-config.mts';
import { type HostedRun, hostedRun } from '../host-client.mts';
import { temporaryTrees } from '../../../../test-support/temporary-trees.mts';

const connect = vi.hoisted(() =>
  vi.fn<(command: string, args: string[], options: object) => unknown>(),
);

vi.mock('node:child_process', async (importOriginal) => {
  const actual = await importOriginal<typeof ChildProcess>();
  return {
    ...actual,
    spawnSync: (command: string, args: string[], options: object) =>
      command === process.execPath
        ? connect(command, args, options)
        : actual.spawnSync(command, args, options),
  };
});

const ALLOWED: Readonly<Record<string, HostedTool>> = {
  'probe.Probe': PLAIN_TOOL,
  'probe.Fresh': { paths: 'resolved', loader: 'fresh' },
};
const trees = temporaryTrees('nitpicker-replies-');

afterAll(() => {
  vi.unstubAllEnvs();
  trees.cleanup();
});

function fakeJava(): string {
  const file = path.join(trees.tree(), 'java');
  writeFileSync(file, `#!/bin/sh\necho 'openjdk version "21.0.1"' >&2\n`);
  chmodSync(file, 0o755);
  return file;
}

let trace = '';

beforeEach(() => {
  connect.mockReset();
  vi.unstubAllEnvs();
  vi.stubEnv('XDG_CACHE_HOME', trees.tree());
  const directory = path.join(trees.tree(), 'hosts');
  mkdirSync(directory, { mode: 0o700 });
  chmodSync(directory, 0o700);
  writeFileSync(
    path.join(directory, HOST_CONFIG_FILE),
    JSON.stringify({ owner: process.pid, classpath: '/none', maxHosts: 4 }),
  );
  trace = path.join(directory, 'trace.log');
  vi.stubEnv('NITPICKER_TOOL_HOSTS', directory);
  vi.stubEnv('NITPICKER_TOOL_HOSTS_TRACE', trace);
});

function run(more: Partial<HostedRun> = {}): HostedRun {
  return { java: fakeJava(), mainClass: 'probe.Probe', args: ['echo'], cwd: tmpdir(), ...more };
}

function answers(reply: object): void {
  connect.mockReturnValue({ status: 0, stdout: JSON.stringify(reply), stderr: '' });
}

function sent(): unknown {
  return parseJson(textOf(fieldOf(connect.mock.calls[0]?.[2], 'input')));
}

describe('the reply of a hosted run', () => {
  it('carries the status and output of the tool', () => {
    answers({ kind: 'result', status: 3, stdout: 'out', stderr: 'err' });

    expect(hostedRun(run(), 1000, ALLOWED)).toEqual({
      pid: 0,
      output: [null, 'out', 'err'],
      stdout: 'out',
      stderr: 'err',
      status: 3,
      signal: null,
    });
    expect(readFileSync(trace, 'utf8')).toBe('hosted probe.Probe\n');
  });

  it('is a timed out spawn when the tool ran out of time', () => {
    answers({ kind: 'timeout' });

    const result = hostedRun(run(), 1000, ALLOWED);

    expect([result?.signal, fieldOf(result?.error, 'code')]).toEqual(['SIGTERM', 'ETIMEDOUT']);
    expect(result?.status).toBeNull();
  });

  it('is a killed spawn when the shared JVM stopped under the tool', () => {
    answers({ kind: 'crashed' });

    const stderr = 'the shared tool JVM stopped while it ran the tool';

    expect(hostedRun(run(), 1000, ALLOWED)).toEqual({
      pid: 0,
      output: [null, '', stderr],
      stdout: '',
      stderr,
      status: null,
      signal: 'SIGKILL',
    });
  });

  it.each([
    [{ status: 0, stdout: JSON.stringify({ kind: 'unavailable', reason: 'busy' }), stderr: '' }],
    [{ status: 0, stdout: 'not json', stderr: '' }],
    [{ status: 1, stdout: '{"kind":"result"}', stderr: '' }],
    [{ status: null, stdout: '', stderr: '', error: new Error('spawn failed') }],
  ])('leaves the tool to the caller when the connection answers %j', (answer) => {
    connect.mockReturnValue(answer);

    expect(hostedRun(run(), 1000, ALLOWED)).toBeUndefined();
    expect(readFileSync(trace, 'utf8')).toBe('fallback probe.Probe\n');
  });

  it('is a timed out spawn when the connection itself times out', () => {
    connect.mockReturnValue({
      status: null,
      stdout: '',
      stderr: '',
      error: Object.assign(new Error('spawnSync ETIMEDOUT'), { code: 'ETIMEDOUT' }),
    });

    const result = hostedRun(run(), 1000, ALLOWED);

    const anyError: unknown = expect.any(Error);
    expect(result).toEqual({
      pid: 0,
      output: [null, '', ''],
      stdout: '',
      stderr: '',
      status: null,
      signal: 'SIGTERM',
      error: anyError,
    });
    expect(fieldOf(result?.error, 'code')).toBe('ETIMEDOUT');
  });
});

describe('the request of a hosted run', () => {
  it('asks for a fresh class loader and waits 15 minutes when no time limit is given', () => {
    answers({ kind: 'result', status: 0, stdout: '', stderr: '' });

    hostedRun(run({ mainClass: 'probe.Fresh', args: ['src'] }), undefined, ALLOWED);

    expect(textsOf(fieldOf(sent(), 'request'))).toEqual([
      'run',
      'fresh',
      'probe.Fresh',
      tmpdir(),
      '',
      'src',
    ]);
    expect(fieldOf(sent(), 'timeoutMs')).toBe(900_000);
  });

  it('leaves the heap size alone when the run sizes it itself', () => {
    vi.stubEnv('JDK_JAVA_OPTIONS', '-Xmx1g');
    answers({ kind: 'result', status: 0, stdout: '', stderr: '' });

    hostedRun(run({ jvmArgs: ['-Dprobe=1'] }), 1000, ALLOWED);

    expect(textsOf(fieldOf(fieldOf(sent(), 'launch'), 'jvmArgs'))).toEqual(['-Dprobe=1']);
  });
});
