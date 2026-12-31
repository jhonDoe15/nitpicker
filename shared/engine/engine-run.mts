import {
  type ChildProcess,
  execFile,
  spawn,
  spawnSync,
  type SpawnSyncReturns,
} from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../processes/run-folder/run-folder.mts';
import { TOOL_RUN_CEILING_MS } from '../processes/deadlines.mts';
import { hasEnded } from '../processes/alive/process-alive.mts';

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
  readonly input?: string | undefined;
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
export const NOT_FOUND: EngineRun = {
  status: undefined,
  stdout: '',
  stderr: 'nitpicker-engine is not available for this platform',
};

function notStarted(error: Error): EngineRun {
  return { status: undefined, stdout: '', stderr: error.message };
}

function runOutcome(result: SpawnSyncReturns<string>): EngineRun {
  if (result.error !== undefined) {
    return notStarted(result.error);
  }
  const said =
    result.stderr === '' || result.stderr.endsWith('\n') ? result.stderr : `${result.stderr}\n`;
  const killed = result.signal === null ? '' : `killed by ${result.signal}\n`;
  return {
    status: result.status ?? undefined,
    stdout: result.stdout,
    stderr: killed === '' ? result.stderr : `${said}${killed}`,
  };
}

export function runEngineSync(
  argumentList: readonly string[],
  { binary, cwd, timeoutMs, environment, input }: EngineOptions,
): EngineRun {
  if (binary === undefined) {
    return NOT_FOUND;
  }
  return runOutcome(
    spawnSync(binary, argumentList, {
      cwd,
      ...(environment === undefined ? {} : { env: environment }),
      timeout: timeoutMs,
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT_BYTES,
      ...(input === undefined ? {} : { input }),
      stdio: [input === undefined ? 'ignore' : 'pipe', 'pipe', 'pipe'],
    }),
  );
}

export const NOT_FINISHED = 'the engine did not finish';
const HELPER_SOURCE = [
  "const { spawnSync } = require('node:child_process');",
  "const { renameSync, writeFileSync } = require('node:fs');",
  'const [done, deadline, binary, ...args] = process.argv.slice(process.versions.deno === undefined ? 1 : 2);',
  'const timeout = Math.max(1, Number(deadline) - Date.now());',
  "const run = spawnSync(binary, args, { encoding: 'utf8', maxBuffer: 200 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'], timeout, killSignal: 'SIGKILL' });",
  "const late = run.error !== undefined && run.error.code === 'ETIMEDOUT';",
  `const stderr = late ? ${JSON.stringify(NOT_FINISHED)} : run.error === undefined ? run.stderr : run.error.message;`,
  "writeFileSync(done + '.part', String(run.status) + ' ' + stderr);",
  "renameSync(done + '.part', done);",
].join('\n');
const POLL_MS = 25;
const HELPER_GRACE_MS = 2000;
const LIVENESS_MS = 500;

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

function endedCheck(child: ChildProcess): () => boolean {
  let next = Date.now() + LIVENESS_MS;
  return () => {
    if (Date.now() < next) {
      return false;
    }
    next = Date.now() + LIVENESS_MS;
    return child.pid === undefined || hasEnded(child.pid);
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
 * Starts the engine in a helper and returns the wait for it. The deadline counts from this call:
 * the helper's spawnSync kills an engine still running then, even after the caller has died. Both
 * stay in the caller's process group, so what kills that group ends them. A helper that ends without
 * a result ends the wait. A helper silent past the
 * grace dies through its ChildProcess, which signals nothing once reaped, so no reused pid is hit.
 */
export function startEngine(
  argumentList: readonly string[],
  {
    binary,
    environment,
    timeoutMs,
    cwd,
  }: {
    readonly binary: string;
    readonly environment: EngineEnvironment;
    readonly timeoutMs: number;
    readonly cwd?: string | undefined;
  },
): EngineHandle {
  const deadline = Date.now() + timeoutMs;
  const directory = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-engine-'));
  const done = path.join(directory, 'done.json');
  const helperArguments = ['-e', HELPER_SOURCE, done, String(deadline), binary, ...argumentList];
  const child = spawn(process.execPath, helperArguments, {
    cwd,
    env: Object.fromEntries(
      Object.entries(environment).filter(
        (entry): entry is [string, string] => entry[1] !== undefined,
      ),
    ),
    stdio: 'ignore',
    windowsHide: true,
  });
  child.on('error', () => undefined);
  child.unref();
  const ended = endedCheck(child);
  return () => {
    const giveUp = deadline + HELPER_GRACE_MS;
    for (const pause of pollsUntil(() => existsSync(done) || ended(), giveUp)) {
      sleep(pause);
    }
    try {
      if (existsSync(done)) {
        return recorded(done);
      }
      child.kill('SIGKILL');
      return { status: undefined, stdout: '', stderr: NOT_FINISHED };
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

type BesideOptions = Omit<EngineOptions, 'input'> & {
  readonly input?: Promise<string> | undefined;
};

type Launched = Pick<ChildProcess, 'stdin'> & { readonly ended: Promise<EngineRun> };

function launchedBeside(
  binary: string,
  argumentList: readonly string[],
  { cwd, timeoutMs, environment }: Omit<BesideOptions, 'binary' | 'input'>,
): Launched {
  const { promise: ended, resolve } = Promise.withResolvers<EngineRun>();
  const { stdin } = execFile(
    binary,
    [...argumentList],
    {
      cwd,
      ...(environment === undefined ? {} : { env: environment }),
      timeout: timeoutMs,
      encoding: 'utf8',
      maxBuffer: MAX_OUTPUT_BYTES,
    },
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
  stdin?.on('error', () => undefined);
  return { stdin, ended };
}

/** Runs the engine beside the caller's own work. The engine waits for an `input` that is not known yet. */
export async function runEngine(
  argumentList: readonly string[],
  { binary, input, ...options }: BesideOptions,
): Promise<EngineRun> {
  if (binary === undefined) {
    return NOT_FOUND;
  }
  const { stdin, ended } = launchedBeside(binary, argumentList, options);
  if (input !== undefined) {
    stdin?.end(await input);
  }
  return ended;
}

export function writtenFile(file: string, text: string): string {
  writeFileSync(file, text);
  return file;
}
