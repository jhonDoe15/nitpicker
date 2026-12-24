import { chmodSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { runGradle } from './gradle-process.mts';
import { executeGradle } from './gradle-execution.mts';
import { readInvocation } from './gradle-supervisor.mts';

const TREE = fileURLToPath(new URL('./test-support/build-tree.mts', import.meta.url));
const OPTIONS = {
  cwd: process.cwd(),
  encoding: 'utf8' as const,
  shell: false,
  timeout: 800,
  maxBuffer: 1024 * 1024,
};

function isRunning(pid: number): boolean {
  try {
    process.kill(pid, 0);
    if (process.platform === 'linux') {
      return readFileSync(`/proc/${String(pid)}/stat`, 'utf8').split(' ')[2] !== 'Z';
    }
    return true;
  } catch (error) {
    const code = fieldOf(error, 'code');
    if (code === 'ESRCH' || code === 'ENOENT') return false;
    throw error;
  }
}

describe('Gradle process deadline', () => {
  it.each(['ignore', 'exit'])(
    'stops descendants when the launcher handles TERM with %s',
    (mode) => {
      const start = Date.now();
      const result = runGradle(process.execPath, [TREE, '0', mode], OPTIONS);
      const pids = (result.stdout ?? '').trim().split('\n').map(Number);
      try {
        expect(fieldOf(result.error, 'code')).toBe('ETIMEDOUT');
        expect(pids).toHaveLength(3);
        expect(pids.every((pid) => !isRunning(pid))).toBe(true);
        expect(Date.now() - start).toBeLessThan(4000);
        expect(isRunning(process.pid)).toBe(true);
      } finally {
        for (const pid of pids) {
          if (isRunning(pid)) process.kill(pid, 'SIGKILL');
        }
      }
    },
  );

  it.each([0, 7])('keeps status %s and both output streams', (status) => {
    const result = runGradle(
      process.execPath,
      [
        '-e',
        `console.log("normal output"); console.error("build failed"); process.exitCode = ${String(status)};`,
      ],
      OPTIONS,
    );
    expect({ status: result.status, stdout: result.stdout, stderr: result.stderr }).toEqual({
      status,
      stdout: 'normal output\n',
      stderr: 'build failed\n',
    });
    expect(result.error).toBeUndefined();
  });

  it('reports spawn errors with the existing diagnostic', () => {
    const result = runGradle('/nitpicker-missing-gradle', [], OPTIONS);
    expect(fieldOf(result.error, 'code')).toBe('ENOENT');
    expect(fieldOf(result.error, 'message')).toBe('spawnSync /nitpicker-missing-gradle ENOENT');
  });

  it('bounds output and stops a build that keeps writing', () => {
    const result = runGradle(
      process.execPath,
      ['-e', 'setInterval(() => console.log("x".repeat(1024)), 1);'],
      { ...OPTIONS, maxBuffer: 2048 },
    );
    expect(fieldOf(result.error, 'code')).toBe('ENOBUFS');
    expect((result.stdout ?? '').length).toBeLessThanOrEqual(2048);
  });
});

const WAIT_FOREVER = 'setInterval(() => {}, 1000);';
const IGNORE_TERM = `process.on('SIGTERM', () => {}); ${WAIT_FOREVER}`;
const GRANDCHILD =
  "['-e', 'setTimeout(() => {}, 4000)'], { detached: true, stdio: ['ignore', 'inherit', 'ignore'] }";
const HOLD_PIPE = `require('node:child_process').spawn(process.execPath, ${GRANDCHILD}); ${IGNORE_TERM}`;
const projectWith = useTempProjects('nitpicker-gradle-execution-');

function invocation(script: string, timeout = 300, command = process.execPath) {
  return { command, args: ['-e', script], options: { timeout, maxBuffer: 1024 } };
}

async function outcome(running: ReturnType<typeof executeGradle>) {
  const { signal, error } = await running;
  return { signal, error };
}

const timedOut = {
  message: `spawnSync ${process.execPath} ETIMEDOUT`,
  code: 'ETIMEDOUT',
};

describe('Gradle execution in this process', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllEnvs();
  });

  it('keeps the output of a build that ends by itself', async () => {
    const run = await executeGradle(
      invocation('process.stdout.write("done"); process.stderr.write("warn")'),
    );

    expect(run).toEqual({
      status: 0,
      signal: null,
      error: undefined,
      stdout: 'done',
      stderr: 'warn',
    });
  });

  it('names the command that cannot be started', async () => {
    const run = await executeGradle(invocation('', 5000, '/nitpicker-missing-gradle'));

    expect(run.error).toEqual({
      message: 'spawnSync /nitpicker-missing-gradle ENOENT',
      code: 'ENOENT',
    });
  });

  it('stops a build whose output passes the buffer', async () => {
    const run = await executeGradle(
      invocation(`process.stdout.write('x'.repeat(4096)); ${WAIT_FOREVER}`, 5000),
    );

    expect([run.stdout, run.error?.code]).toEqual(['', 'ENOBUFS']);
  });

  it('kills a build that ignores TERM', async () => {
    expect(await outcome(executeGradle(invocation(IGNORE_TERM)))).toEqual({
      signal: 'SIGKILL',
      error: timedOut,
    });
  });

  it('gives up on output a detached grandchild keeps open', async () => {
    expect(await outcome(executeGradle(invocation(HOLD_PIPE)))).toEqual({
      signal: 'SIGKILL',
      error: timedOut,
    });
  });

  it('stops once for repeated interrupts, also before a missing command has a process', async () => {
    const running = executeGradle(invocation('', 5000, '/nitpicker-missing-gradle'));
    process.emit('SIGHUP');
    process.emit('SIGHUP');

    expect((await running).error).toEqual({
      message: 'Gradle interrupted by SIGHUP',
      code: 'EINTR',
    });
  });

  it.each<[string, unknown]>([
    ['with a code', Object.assign(new Error('denied'), { code: 'EPERM' })],
    ['without one', 'denied'],
  ])('keeps its own error when signalling the group fails %s', async (_name, failure) => {
    const kill = process.kill.bind(process);
    vi.spyOn(process, 'kill').mockImplementation((pid, signal) => {
      kill(pid, signal);
      throw failure;
    });

    expect((await executeGradle(invocation(WAIT_FOREVER))).error).toEqual(timedOut);
  });

  it('kills the child itself on Windows when taskkill cannot run', async () => {
    vi.stubEnv('PATH', projectWith({}));

    expect(await outcome(executeGradle(invocation(WAIT_FOREVER), 'win32'))).toEqual({
      signal: 'SIGKILL',
      error: timedOut,
    });
  });

  it('leaves the tree to taskkill on Windows and reaps the output', async () => {
    const tools = projectWith({ taskkill: '#!/bin/sh\nkill -9 "$2"\n' });
    chmodSync(path.join(tools, 'taskkill'), 0o755);
    vi.stubEnv('PATH', `${tools}:/usr/bin:/bin`);

    expect(await outcome(executeGradle(invocation(WAIT_FOREVER), 'win32'))).toEqual({
      signal: 'SIGKILL',
      error: timedOut,
    });
  });
});

async function* chunks(...texts: readonly string[]): AsyncIterable<Buffer> {
  for (const text of texts) {
    yield Buffer.from(await Promise.resolve(text));
  }
}

describe('the Gradle supervisor input', () => {
  it('reads an invocation split over chunks', async () => {
    const read = await readInvocation(chunks('{"command":"g","args":[],', '"options":{}}'));

    expect(read).toEqual({ command: 'g', args: [], options: {} });
  });

  it.each(['null', '{"command":1}', '{"command":"g","args":1}', '{"command":"g","args":[]}'])(
    'refuses %s',
    async (text) => {
      await expect(readInvocation(chunks(text))).rejects.toThrow(
        'The Gradle supervisor reads { command, args, options } from stdin',
      );
    },
  );
});
