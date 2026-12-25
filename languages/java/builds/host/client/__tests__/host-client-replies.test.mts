import type * as ChildProcess from 'node:child_process';
import { mkdirSync, readdirSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { threadId } from 'node:worker_threads';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fieldOf, parseJson } from '../../../../../../shared/values/readers.mts';
import { temporaryTrees } from '../../../../test-support/temporary-trees.mts';
import { HOST_CONFIG_FILE, type HostedTool, PLAIN_TOOL } from '../../config/host-config.mts';
import { HOSTS_VARIABLE, TRACE_VARIABLE } from '../../config/host-environment.config.mts';
import { READY } from '../../config/host-files.mts';
import { stopAllHosts } from '../../session/host-session.mts';
import { type HostedRun, hostedRun } from '../host-client.mts';
import {
  type AnsweringHost,
  answeringHost,
  configureHosts,
  LABEL_VARIABLE,
} from './test-support/answering-host.mts';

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

const ALLOWED: Readonly<Record<string, HostedTool>> = {
  'probe.Probe': PLAIN_TOOL,
  'probe.Fresh': {
    paths: 'resolved',
    loader: 'fresh',
    pooled: false,

    launchedInCwd: false,
  },
  'probe.Pooled': {
    paths: 'resolved',
    loader: 'warm',
    pooled: true,

    launchedInCwd: true,
  },
};
const LONG_MS = 20_000;
const LATER_MS = 10 * 60 * 1000;
const trees = temporaryTrees('nph-');
let host: AnsweringHost;
let trace = '';

beforeEach(() => {
  nodeStarts.count = 0;
  host = answeringHost(trees.tree());
  configureHosts(host.hosts);
  trace = path.join(host.hosts, 'trace.log');
  vi.stubEnv('XDG_CACHE_HOME', trees.tree());
  vi.stubEnv(HOSTS_VARIABLE, host.hosts);
  vi.stubEnv(TRACE_VARIABLE, trace);
  vi.stubEnv(LABEL_VARIABLE, 'first');
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.useRealTimers();
  stopAllHosts(host.hosts);
});

afterAll(() => {
  vi.unstubAllEnvs();
  trees.cleanup();
});

function call(
  wish: string,
  timeoutMs: number | undefined = LONG_MS,
  more: Partial<HostedRun> = {},
) {
  const run = { java: host.java, mainClass: 'probe.Probe', args: [wish], cwd: tmpdir(), ...more };
  return hostedRun(run, timeoutMs, ALLOWED);
}

function failureOf(result: ReturnType<typeof call>): unknown[] {
  return [result?.status, result?.signal, fieldOf(result?.error, 'code')];
}

function requested(loader: string, mainClass: string, wish: string): string {
  return JSON.stringify(['run', loader, mainClass, tmpdir(), '', wish]);
}

describe('the reply of a hosted run', () => {
  it('carries the status and output of the tool, from one host and without a Node process', () => {
    const stdout = requested('warm', 'probe.Probe', 'echo');
    const expected = {
      pid: 0,
      output: [null, stdout, 'err'],
      stdout,
      stderr: 'err',
      status: 3,
      signal: null,
    };

    expect([call('echo'), call('echo')]).toEqual([expected, expected]);
    expect(host.starts()).toBe('first\n');
    expect(nodeStarts.count).toBe(0);
    expect(readFileSync(trace, 'utf8')).toBe('hosted probe.Probe\nhosted probe.Probe\n');
  });

  it('is a killed spawn when the host dies mid-call, and the next call gets a new host', () => {
    call('echo');
    const died = call('die');
    vi.stubEnv(LABEL_VARIABLE, 'second');

    expect(failureOf(died)).toEqual([null, 'SIGKILL', undefined]);
    expect(died?.stderr).toBe('the shared tool JVM stopped while it ran the tool');
    expect(call('echo')?.status).toBe(3);
    expect(host.starts()).toBe('first\nsecond\n');
  });

  it('is a timed out spawn when the tool ran out of time', () => {
    call('echo');

    expect(failureOf(call('hang', 300))).toEqual([null, 'SIGTERM', 'ETIMEDOUT']);
    expect(call('echo')?.status).toBe(3);
  });

  it('is a timed out spawn that ends the host when the worker itself does not answer', () => {
    call('echo');
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.spyOn(Atomics, 'wait').mockImplementation(() => {
      vi.setSystemTime(Date.now() + LATER_MS);
      return 'timed-out';
    });

    expect(failureOf(call('hang'))).toEqual([null, 'SIGTERM', 'ETIMEDOUT']);
    expect(readdirSync(host.hosts).filter((name) => name.endsWith(READY))).toEqual([]);
  });

  it('fails when JSON null does not read as null', () => {
    const parse = JSON.parse.bind(JSON);
    vi.spyOn(JSON, 'parse').mockImplementation((text: string): unknown =>
      text === 'null' ? 1 : parse(text),
    );

    expect(() => call('echo')).toThrow(new TypeError('JSON null is not null'));
  });

  it('leaves the tool to the caller when the host is busy', () => {
    expect(call('busy')).toBeUndefined();
    expect(readFileSync(trace, 'utf8')).toBe('fallback probe.Probe\n');
  });
});

describe('the lease of a hosted run', () => {
  function leases(): string[] {
    return readdirSync(host.hosts).filter((name) => name.includes('.lease-'));
  }

  it('is held only while the run waits for the answer', () => {
    const during: number[] = [];
    const wait = Atomics.wait.bind(Atomics);
    vi.spyOn(Atomics, 'wait').mockImplementation((signal, index, value, timeout) => {
      during.push(leases().length);
      return signal instanceof Int32Array ? wait(signal, index, value, timeout) : 'timed-out';
    });
    call('echo');

    expect(new Set(during)).toEqual(new Set([1]));
    expect(leases()).toEqual([]);
  });

  it('leaves the tool to the caller when it cannot be taken', () => {
    call('echo');
    const [ready = ''] = readdirSync(host.hosts).filter((name) => name.endsWith(READY));
    const lease = `${path.basename(ready, READY)}.lease-${String(process.pid)}-${String(threadId)}`;
    mkdirSync(path.join(host.hosts, lease));

    expect(call('echo')).toBeUndefined();
  });
});

describe('the request of a hosted run', () => {
  it('asks for a fresh class loader and runs without a time limit of its own', () => {
    const result = hostedRun(
      { java: host.java, mainClass: 'probe.Fresh', args: ['src'], cwd: tmpdir() },
      undefined,
      ALLOWED,
    );

    expect(parseJson(result?.stdout ?? '')).toEqual([
      'run',
      'fresh',
      'probe.Fresh',
      tmpdir(),
      '',
      'src',
    ]);
  });

  it('leaves the heap size alone when the run sizes it itself', () => {
    vi.stubEnv('JDK_JAVA_OPTIONS', '-Xmx1g');
    call('echo', LONG_MS, { jvmArgs: ['-Dprobe=1'] });

    const flags = host.flags().split(' ');

    expect(flags[0]).toBe('-Dprobe=1');
    expect(flags.filter((flag) => /^-Xmx|RAMPercentage/u.test(flag))).toEqual([]);
  });
});

describe('a pooled tool', () => {
  const pooled = { mainClass: 'probe.Pooled' };

  it('starts its host in the working directory of the job', () => {
    const cwd = realpathSync(trees.tree());
    call('echo', LONG_MS, { ...pooled, cwd });

    expect(host.directories()).toBe(`${cwd}\n`);
  });

  it('asks a second host when the first is busy, and gives up when both are', () => {
    expect(call('busy', 4000, pooled)).toBeUndefined();
    expect(host.starts()).toBe('first\nfirst\n');
  });
});

describe('a pooled tool with one host', () => {
  it('waits for it while it is busy', () => {
    writeFileSync(
      path.join(host.hosts, HOST_CONFIG_FILE),
      JSON.stringify({ owner: process.pid, classpath: '/none', maxHosts: 2 }),
    );
    const startedAt = Date.now();

    expect(call('busy', 2000, { mainClass: 'probe.Pooled' })).toBeUndefined();
    expect(Date.now() - startedAt).toBeGreaterThanOrEqual(1000);
  });
});
