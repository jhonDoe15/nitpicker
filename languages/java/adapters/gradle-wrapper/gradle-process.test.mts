import { EventEmitter } from 'node:events';
import { chmodSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { PassThrough, Readable } from 'node:stream';
import { fileURLToPath } from 'node:url';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { executeGradle } from './gradle-execution.mts';
import { runGradle } from './gradle-process.mts';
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

const OVERFLOW = { code: 'ENOBUFS', message: 'Gradle output exceeded maxBuffer (ENOBUFS)' };

class FakeGradle extends EventEmitter {
  readonly stdout = new PassThrough();
  readonly stderr = new PassThrough();
  readonly exitCode = null;
  readonly signalCode = null;
  readonly pid: number | undefined;

  constructor(pid?: number) {
    super();
    this.pid = pid;
  }

  kill(): boolean {
    return true;
  }

  unref(): void {
    this.removeAllListeners();
  }
}

function launched(child: FakeGradle, maxBuffer = 1024) {
  return executeGradle(
    { command: 'gradle', args: [], options: { timeout: 1000, maxBuffer } },
    () => child,
  );
}

function fails(code: string): () => true {
  return () => {
    throw Object.assign(new Error(`kill ${code}`), { code });
  };
}

describe.skipIf(process.platform === 'win32')('a Gradle process that will not stop', () => {
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('is signalled, then killed, then given up on after its deadline', async () => {
    vi.useFakeTimers();
    const kill = vi.spyOn(process, 'kill').mockImplementation(() => true);
    const outcome = launched(new FakeGradle(41));

    await vi.advanceTimersByTimeAsync(2500);

    expect(await outcome).toEqual({
      status: null,
      signal: null,
      error: { code: 'ETIMEDOUT', message: 'spawnSync gradle ETIMEDOUT' },
      stdout: '',
      stderr: '',
    });
    expect(kill.mock.calls).toEqual([
      [-41, 'SIGTERM'],
      [-41, 'SIGKILL'],
    ]);
  });

  it('is stopped once when it keeps writing past the output limit', async () => {
    const kill = vi.spyOn(process, 'kill').mockImplementation(fails('ESRCH'));
    const child = new FakeGradle(42);
    const outcome = launched(child, 4);

    child.stdout.write('too long');
    child.stdout.write('and more');
    child.emit('close', 1, null);

    expect(await outcome).toEqual({
      status: 1,
      signal: null,
      error: OVERFLOW,
      stdout: '',
      stderr: '',
    });
    expect(kill.mock.calls).toEqual([
      [-42, 'SIGTERM'],
      [-42, 'SIGKILL'],
    ]);
  });

  it('hands over what it wrote within the limit when it ends by itself', async () => {
    const child = new FakeGradle(44);
    const outcome = launched(child);

    child.stdout.write('done');
    child.emit('close', 0, null);

    expect(await outcome).toEqual({
      status: 0,
      signal: null,
      error: undefined,
      stdout: 'done',
      stderr: '',
    });
  });

  it('reports the error of a child that failed after it started', async () => {
    const child = new FakeGradle(45);
    const outcome = launched(child);

    child.emit('error', Object.assign(new Error('gone'), { code: 'EIO' }));
    child.emit('close', 1, null);

    expect(await outcome).toEqual({
      status: 1,
      signal: null,
      error: { code: 'EIO', message: 'spawnSync gradle EIO' },
      stdout: '',
      stderr: '',
    });
  });

  it('reports a signal the system refused when nothing else failed first', async () => {
    vi.spyOn(process, 'kill').mockImplementation(fails('EPERM'));
    const child = new FakeGradle(43);
    const outcome = launched(child, 0);

    child.stderr.write('x');
    child.emit('error', Object.assign(new Error('gone'), { code: 'EIO' }));
    child.emit('close', null, 'SIGTERM');
    child.emit('close', null, 'SIGTERM');

    expect(await outcome).toEqual({
      status: null,
      signal: 'SIGTERM',
      error: OVERFLOW,
      stdout: '',
      stderr: '',
    });
  });

  it('keeps the error of a child that could not start, without a process to signal', async () => {
    const child = new FakeGradle();
    const outcome = launched(child, 0);

    child.emit('error', new Error('no code'));
    child.stdout.write('x');
    child.emit('close', 0, null);

    expect(await outcome).toEqual({
      status: 0,
      signal: null,
      error: OVERFLOW,
      stdout: '',
      stderr: '',
    });
  });
});

describe.skipIf(process.platform === 'win32')('a Gradle process on Windows', () => {
  const tree = scratchTrees('nitpicker-taskkill-');
  const platform = Object.getOwnPropertyDescriptor(process, 'platform');

  afterEach(() => {
    Object.defineProperty(process, 'platform', platform ?? { value: 'linux' });
    vi.useRealTimers();
    vi.unstubAllEnvs();
  });

  it.each([
    ['taskkill ran', { taskkill: '#!/bin/sh\nexit 0\n' }, []],
    ['taskkill could not be started', {}, [['SIGKILL']]],
  ])('has its whole tree stopped after its deadline when %s', async (_case, files, killed) => {
    const bin = tree(files);
    for (const name of Object.keys(files)) {
      chmodSync(path.join(bin, name), 0o755);
    }
    vi.stubEnv('PATH', bin);
    Object.defineProperty(process, 'platform', { value: 'win32' });
    vi.useFakeTimers();
    const child = new FakeGradle(46);
    const kill = vi.spyOn(child, 'kill');
    const outcome = launched(child);

    await vi.advanceTimersByTimeAsync(2000);

    expect(await outcome).toEqual({
      status: null,
      signal: null,
      error: { code: 'ETIMEDOUT', message: 'spawnSync gradle ETIMEDOUT' },
      stdout: '',
      stderr: '',
    });
    expect(kill.mock.calls).toEqual(killed);
  });
});

describe('the request the Gradle supervisor reads', () => {
  function chunks(text: string): Readable {
    return Readable.from([Buffer.from(text.slice(0, 3)), Buffer.from(text.slice(3))]);
  }

  it('is the command, its arguments and the spawn options', async () => {
    const invocation = { command: 'gradle', args: ['check'], options: { timeout: 1 } };

    expect(await readInvocation(chunks(JSON.stringify(invocation)))).toEqual(invocation);
  });

  it.each([
    'null',
    '{"command":1,"args":[],"options":{}}',
    '{"command":"g","args":"","options":{}}',
    '{"command":"g","args":[],"options":null}',
  ])('is refused when it is %s', async (text) => {
    await expect(readInvocation(chunks(text))).rejects.toThrow(
      new TypeError('The Gradle supervisor reads { command, args, options } from stdin'),
    );
  });
});

describe("the engine's log", () => {
  it('is not passed to Gradle, which runs the code of the project', () => {
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', '/log');
    const script = 'process.stdout.write(process.env.NITPICKER_ENGINE_CRASHES ?? "none")';

    expect(runGradle(process.execPath, ['-e', script], OPTIONS).stdout).toBe('none');
  });
});
