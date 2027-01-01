import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { once } from 'node:events';
import { SHARE_CHECKS, startPackageTask } from './package-host.mts';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import {
  startRunHosts,
  type RunHosts,
} from '../../../../projects/run/execution/run-hosts/run-hosts.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { executeAnalyzerTask } from '../../process.mts';
import { task, waitForFile } from '../../test-support/analyzer-task.mts';
import { startMemoryBroker } from '../../memory/memory-broker.mts';
import { endIdleHosts, idleHostCount } from '../idle-hosts.mts';

let root: string;
let hosts: RunHosts;

beforeEach(async () => {
  root = mkdtempSync(path.join(tmpdir(), 'package-host-'));
  for (const name of ['first', 'second']) mkdirSync(path.join(root, name));
  writeFileSync(
    path.join(root, 'probe.mjs'),
    `
import { renameSync, rmSync, writeFileSync } from 'node:fs';
let calls = 0;
export async function hostedRun(args, output, env) {
  if (env.CLEANUP) {
    writeFileSync(env.CLEANUP, 'temp');
    process.once('SIGTERM', () => {
      rmSync(env.CLEANUP, { force: true });
      process.exit(143);
    });
  }
  if (env.IGNORE_TERM) {
    process.on('SIGTERM', () => {});
  }
  if (env.HANG) {
    writeFileSync(env.HANG + '.tmp', String(process.pid));
    renameSync(env.HANG + '.tmp', env.HANG);
    await new Promise(() => setInterval(() => {}, 1000));
  }
  if (env.REFUSE && process.cwd().endsWith('second') && calls) {
    output.stdout.write('discard');
    return 75;
  }
  output.stderr.write('diagnostic');
  const message = [process.pid, ++calls, env.PACKAGE].join('/');
  const finding = {tool:'probe',rule:'r',path:'a',identity:'i',message,classification:'enforceable'};
  output.stdout.write(JSON.stringify({findings:[finding]}));
  return Number(env.STATUS ?? 0);
}`,
  );
  hosts = await startRunHosts({}, { checks: 'parallel' });
});

afterEach(async () => {
  endIdleHosts();
  await hosts.close();
  rmSync(root, { recursive: true, force: true });
});

function probe(folder: string, kind: string, extra: NodeJS.ProcessEnv = {}) {
  return {
    ...task('probe'),
    timeoutMs: 30_000,
    invocation: {
      command: process.execPath,
      cwd: path.join(root, folder),
      launch: 'hosted' as const,
      args: [path.join(root, 'probe.mjs'), '--kind', kind],
      env: { ...hosts.environment, PACKAGE: folder, ...extra },
    },
  };
}

async function answer(folder: string, kind: string, extra?: NodeJS.ProcessEnv) {
  const result = await executeAnalyzerTask(probe(folder, kind, extra));
  return String(fieldOf(result.findings[0], 'message')).split('/');
}

async function answerArgs(folder: string, args: readonly string[]) {
  const check = probe(folder, 'coupling');
  const result = await executeAnalyzerTask({
    ...check,
    invocation: { ...check.invocation, args },
  });
  return String(fieldOf(result.findings[0], 'message')).split('/');
}

it.each([
  'prettier',
  'typecheck',
  'coding-standards',
  'coupling',
  'test-runtime',
  'duplicates',
  'dead-code',
])('shares %s across folders with the current environment', async (kind) => {
  const [pid] = await answer('first', kind);
  expect(await answer('second', kind)).toEqual([pid, '2', 'second']);
});

it.each(['entry-points-runner.mjs', 'entry-points-runner.mts'])(
  'shares %s across folders without a --kind flag',
  async (script) => {
    const runner = path.join(root, script);
    writeFileSync(runner, readFileSync(path.join(root, 'probe.mjs'), 'utf8'));
    const args = [runner, '--source-root', 'src'];
    const [pid] = await answerArgs('first', args);
    expect(await answerArgs('second', args)).toEqual([pid, '2', 'second']);
  },
);

it('keeps other scripts without --kind in the project pool', async () => {
  const args = [path.join(root, 'probe.mjs'), '--source-root', 'src'];
  const [pid] = await answerArgs('first', args);
  expect(await answerArgs('second', args)).not.toContain(pid);
});

it.each(['structure', 'architecture'])('keeps %s in the project pool', async (kind) => {
  const [pid] = await answer('first', kind);
  expect(await answer('second', kind)).not.toContain(pid);
});

it('keeps other scripts without a --kind flag in the project pool', async () => {
  const run = async (folder: string) => {
    const check = probe(folder, 'unused');
    const result = await executeAnalyzerTask({
      ...check,
      invocation: { ...check.invocation, args: [path.join(root, 'probe.mjs')] },
    });
    return String(fieldOf(result.findings[0], 'message')).split('/');
  };
  const [pid] = await run('first');
  expect(await run('second')).not.toContain(pid);
});

it.each(['off', '', undefined, 'missing'])(
  'uses the local host for address %s',
  async (address) => {
    const env = { NITPICKER_RUN_HOSTS: address };
    const [pid] = await answer('first', 'coupling', env);
    expect(await answer('second', 'coupling', env)).not.toContain(pid);
  },
);

it('keeps package checks local for a small run with shared graph hosts', async () => {
  const env = { [SHARE_CHECKS]: '0' };
  const [pid] = await answer('first', 'coupling', env);
  expect(await answer('second', 'coupling', env)).not.toContain(pid);
});

it('retries a refusal locally with a clean output file', async () => {
  await answer('first', 'coupling');
  expect(await answer('second', 'coupling', { REFUSE: 'yes' })).toEqual([
    expect.any(String),
    '1',
    'second',
  ]);
});

it('reports the failed task with its diagnostic', async () => {
  await expect(answer('first', 'coupling', { STATUS: '2' })).rejects.toThrow('diagnostic');
});

it('terminates a running check on cancellation and lets SIGTERM clean up temporary files', async () => {
  const stop = new AbortController();
  const file = path.join(root, 'pid');
  const temp = path.join(root, 'temp-policy');
  const running = executeAnalyzerTask(probe('first', 'typecheck', { HANG: file, CLEANUP: temp }), {
    signal: stop.signal,
  });
  await waitForFile(file);
  expect(existsSync(temp)).toBe(true);
  stop.abort();
  await expect(running).rejects.toThrow('stopped');
  expect(existsSync(temp)).toBe(false);
  const pid = Number(readFileSync(file, 'utf8'));
  expect(pid).toBeGreaterThan(0);
  await vi.waitFor(
    () => {
      expect(() => process.kill(pid, 0)).toThrow('ESRCH');
    },
    { timeout: 5000 },
  );
});

it('force-kills a shared host that ignores SIGTERM and cancels before connect', async () => {
  const stop = new AbortController();
  const file = path.join(root, 'stubborn-pid');
  const running = executeAnalyzerTask(
    probe('first', 'typecheck', { HANG: file, IGNORE_TERM: '1' }),
    { signal: stop.signal },
  );
  await waitForFile(file);
  stop.abort();
  await expect(running).rejects.toThrow('stopped');
  const pid = Number(readFileSync(file, 'utf8'));
  await vi.waitFor(
    () => {
      expect(() => process.kill(pid, 0)).toThrow('ESRCH');
    },
    { timeout: 5000 },
  );
  const earlyStop = new AbortController();
  const early = executeAnalyzerTask(probe('first', 'typecheck'), { signal: earlyStop.signal });
  earlyStop.abort();
  await expect(early).rejects.toThrow('stopped');
});

it('keeps the analyzer deadline when the host hangs', async () => {
  const hung = probe('first', 'duplicates', { HANG: path.join(root, 'pid') });
  await expect(executeAnalyzerTask({ ...hung, timeoutMs: 300 })).rejects.toThrow('timed out');
});

it('withdraws a queued check at its deadline and releases the occupied slot on abort', async () => {
  await hosts.close();
  hosts = await startRunHosts({ NITPICKER_MAX_PARALLEL: '2' }, { workers: 2, checks: 'single' });
  const stop = new AbortController();
  const file = path.join(root, 'pid');
  const running = executeAnalyzerTask(probe('first', 'coupling', { HANG: file }), {
    signal: stop.signal,
  });
  await waitForFile(file);
  const queued = probe('second', 'duplicates');
  await expect(executeAnalyzerTask({ ...queued, timeoutMs: 500 })).rejects.toThrow('timed out');
  stop.abort();
  await expect(running).rejects.toThrow('stopped');
  expect(await answer('second', 'duplicates')).toEqual([expect.any(String), '1', 'second']);
});

it('limits idle package hosts to analyzer parallelism', async () => {
  await hosts.close();
  hosts = await startRunHosts({ NITPICKER_MAX_PARALLEL: '2' }, { workers: 2, checks: 'parallel' });
  const options = (limit: number) => ({ NODE_OPTIONS: `--stack-trace-limit=${String(limit)}` });
  const [first] = await answer('first', 'coupling', options(1));
  const [second] = await answer('first', 'coupling', options(2));
  await answer('first', 'coupling', options(3));
  expect(idleHostCount()).toBe(2);
  expect(await answer('second', 'coupling', options(2))).toContain(second);
  expect(await answer('second', 'coupling', options(1))).not.toContain(first);
});

it('returns the idle lease when the next task needs the whole budget', async () => {
  await hosts.close();
  const broker = await startMemoryBroker(512);
  try {
    hosts = await startRunHosts({}, { memory: broker.idle, checks: 'parallel' });
    const [pid] = await answer('first', 'duplicates');
    expect(idleHostCount()).toBe(1);
    const release = await broker.resident?.acquire(512);
    expect(idleHostCount()).toBe(0);
    release?.();
    expect(await answer('second', 'duplicates')).not.toContain(pid);
  } finally {
    await broker.close();
  }
});

it('drops the idle host when the run has no memory left', async () => {
  await hosts.close();
  const broker = await startMemoryBroker(256);
  const release = await broker.resident?.acquire(256);
  try {
    expect(broker.idle?.tryAcquire).toBeTypeOf('function');
    hosts = await startRunHosts({}, { memory: broker.idle, checks: 'parallel' });
    await answer('first', 'duplicates');
    await vi.waitFor(
      () => {
        expect(idleHostCount()).toBe(0);
      },
      { timeout: 5000 },
    );
  } finally {
    release?.();
    await broker.close();
  }
});

it('runs without an explicit working directory and leaves incomplete kinds local', async () => {
  const check = probe('first', 'coupling');
  const invocation = { ...check.invocation, cwd: undefined };
  const first = await executeAnalyzerTask({ ...check, invocation });
  expect(first.findings).toHaveLength(1);
  const partial = await executeAnalyzerTask({
    ...check,
    invocation: { ...invocation, args: invocation.args.slice(0, -1) },
  });
  expect(partial.findings).toHaveLength(1);
});

it('reports a local launch failure if the shared host is unreachable', async () => {
  const check = probe('missing', 'duplicates', { NITPICKER_RUN_HOSTS: path.join(root, 'gone') });
  await expect(executeAnalyzerTask(check)).rejects.toThrow('ENOENT');
});

it('reports an output file lost before the local retry', async () => {
  const check = probe('first', 'duplicates', { NITPICKER_RUN_HOSTS: path.join(root, 'gone') });
  const run = startPackageTask(check.invocation, path.join(root, 'lost'));
  const failures: unknown[] = await once(run.events, 'error');
  expect(fieldOf(failures[0], 'code')).toBe('ENOENT');
});
