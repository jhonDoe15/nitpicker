import { execFile, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { TOOL_RUN_CEILING_MS } from '../processes/deadlines.mts';

export type EngineRun = {
  readonly status: number | undefined;
  readonly stdout: string;
  readonly stderr: string;
};

export type EngineOptions = {
  readonly binary: string | undefined;
  readonly cwd?: string | undefined;
  readonly timeoutMs?: number | undefined;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};

export type EngineEnvironment = Readonly<Record<string, string | undefined>>;
export type EngineStart = (
  argumentList: readonly string[],
  options: {
    readonly binary: string;
    readonly environment: EngineEnvironment;
    readonly timeoutMs?: number | undefined;
  },
) => EngineRun;
/** Waits for an engine started earlier and returns how it ended. */
export type EngineHandle = () => EngineRun;
export type EngineLaunch = (
  argumentList: readonly string[],
  options: { readonly binary: string; readonly environment: EngineEnvironment },
) => EngineHandle;
export type EngineLog = { write(text: string): unknown };
/** `launch` replaces how a call starts (tests); `run` makes every call block until it ends. */
export type EngineHooks = {
  readonly run?: EngineStart;
  readonly launch?: EngineLaunch;
  readonly log?: EngineLog;
};
export type EngineCall = {
  readonly binary: string;
  readonly environment: EngineEnvironment;
  readonly run: EngineStart;
};

const MAX_OUTPUT_BYTES = 200 * 1024 * 1024;
const NOT_FOUND: EngineRun = {
  status: undefined,
  stdout: '',
  stderr: 'nitpicker-engine is not available for this platform',
};

function notStarted(error: Error): EngineRun {
  return { status: undefined, stdout: '', stderr: error.message };
}

export function runEngineSync(
  argumentList: readonly string[],
  { binary, cwd, timeoutMs, environment }: EngineOptions,
): EngineRun {
  if (binary === undefined) {
    return NOT_FOUND;
  }
  const result = spawnSync(binary, argumentList, {
    cwd,
    ...(environment === undefined ? {} : { env: environment }),
    timeout: timeoutMs,
    encoding: 'utf8',
    maxBuffer: MAX_OUTPUT_BYTES,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  return result.error === undefined
    ? { status: result.status ?? undefined, stdout: result.stdout, stderr: result.stderr }
    : notStarted(result.error);
}

const HELPER_SOURCE = [
  "const { spawnSync } = require('node:child_process');",
  "const { renameSync, writeFileSync } = require('node:fs');",
  'const [done, binary, ...args] = process.argv.slice(1);',
  "const run = spawnSync(binary, args, { encoding: 'utf8', maxBuffer: 200 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'] });",
  'const stderr = run.error === undefined ? run.stderr : run.error.message;',
  "writeFileSync(done + '.part', String(run.status) + ' ' + stderr);",
  "renameSync(done + '.part', done);",
].join('\n');
const POLL_MS = 25;
const KILL_WAIT_MS = 10_000;

const NO_STATUS = 'null';

function sleep(milliseconds: number): void {
  Atomics.wait(
    new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)),
    0,
    0,
    milliseconds,
  );
}

function pollsUntil(isDone: () => boolean, deadline: number): Iterable<number> {
  return {
    [Symbol.iterator]: () => ({
      next: (): IteratorResult<number, undefined> =>
        isDone() || Date.now() >= deadline
          ? { done: true, value: undefined }
          : { done: false, value: POLL_MS },
    }),
  };
}

function recorded(done: string): EngineRun {
  const text = readFileSync(done, 'utf8');
  const end = text.indexOf(' ');
  const status = text.slice(0, end);
  return {
    status: status === NO_STATUS ? undefined : Number(status),
    stdout: '',
    stderr: text.slice(end + 1),
  };
}

/**
 * Kills an engine helper and every process it started. Off Windows the helper leads its own process
 * group, so one signal reaches the engine too, and a wrapper script's children. False when nothing
 * was left to kill.
 */
export function stopEngineTree(
  pid: number | undefined,
  platform: NodeJS.Platform = process.platform,
): boolean {
  if (pid === undefined) {
    return false;
  }
  if (platform === 'win32') {
    const result = spawnSync('taskkill', ['/PID', String(pid), '/T', '/F'], {
      windowsHide: true,
      timeout: KILL_WAIT_MS,
    });
    return result.status === 0;
  }
  try {
    process.kill(-pid, 'SIGKILL');
    return true;
  } catch {
    return false;
  }
}

/**
 * Starts the engine in a helper process and returns the wait for it. The deadline counts from this
 * call, so a wait that starts late gives the engine no extra time. An engine still running at the
 * deadline is killed with its helper before the helper's folder goes, so a hung engine is not left
 * behind.
 */
export function startEngine(
  argumentList: readonly string[],
  {
    binary,
    environment,
    timeoutMs,
  }: {
    readonly binary: string;
    readonly environment: EngineEnvironment;
    readonly timeoutMs: number;
  },
): EngineHandle {
  const deadline = Date.now() + timeoutMs;
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-'));
  const done = path.join(directory, 'done.json');
  const child = spawn(process.execPath, ['-e', HELPER_SOURCE, done, binary, ...argumentList], {
    env: Object.fromEntries(
      Object.entries(environment).filter(
        (entry): entry is [string, string] => entry[1] !== undefined,
      ),
    ),
    stdio: 'ignore',
    windowsHide: true,
    detached: process.platform !== 'win32',
  });
  child.on('error', () => undefined);
  child.unref();
  const started = child.pid !== undefined;
  return () => {
    for (const pause of pollsUntil(() => !started || existsSync(done), deadline)) {
      sleep(pause);
    }
    try {
      if (existsSync(done)) {
        return recorded(done);
      }
      stopEngineTree(child.pid);
      return { status: undefined, stdout: '', stderr: 'the engine did not finish' };
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
  };
}

/**
 * The launch a caller's hooks ask for: a test's `launch`, a blocking `run`, or the engine itself.
 * `detached` starts it in the background under the tool ceiling, for a caller that collects the
 * waits later; `blocking` runs each call to its end before it returns.
 */
export function engineLaunch(
  { run, launch }: Pick<EngineHooks, 'run' | 'launch'>,
  mode: 'detached' | 'blocking',
): EngineLaunch {
  if (launch !== undefined) {
    return launch;
  }
  if (mode === 'detached' && run === undefined) {
    return (argumentList, options) =>
      startEngine(argumentList, { ...options, timeoutMs: TOOL_RUN_CEILING_MS });
  }
  const start = run ?? ((argumentList, options) => runEngineSync(argumentList, options));
  return (argumentList, options) => {
    const result = start(argumentList, options);
    return () => result;
  };
}

export function runEngine(
  argumentList: readonly string[],
  { binary, cwd, timeoutMs }: EngineOptions,
): Promise<EngineRun> {
  if (binary === undefined) {
    return Promise.resolve(NOT_FOUND);
  }
  return new Promise((resolve) => {
    execFile(
      binary,
      [...argumentList],
      { cwd, timeout: timeoutMs, encoding: 'utf8', maxBuffer: MAX_OUTPUT_BYTES },
      (error, stdout, stderr) => {
        if (error === null) {
          resolve({ status: 0, stdout, stderr });
        } else if (typeof error.code === 'number') {
          resolve({ status: error.code, stdout, stderr });
        } else {
          resolve(notStarted(error));
        }
      },
    );
  });
}

export function writtenFile(file: string, text: string): string {
  writeFileSync(file, text);
  return file;
}
