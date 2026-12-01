import { execFile, spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { TOOL_RUN_CEILING_MS } from '../processes/deadlines.mts';
import { fieldOf, parseJson } from '../values/readers.mts';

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
  options: { readonly binary: string; readonly environment: EngineEnvironment },
) => EngineRun;
/** Waits for an engine started earlier and returns how it ended. */
export type EngineHandle = () => EngineRun;
export type EngineLaunch = (
  argumentList: readonly string[],
  options: { readonly binary: string; readonly environment: EngineEnvironment },
) => EngineHandle;
export type EngineLog = { write(text: string): unknown };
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

// Runs the engine in a helper process that records how it ended in a file, so the caller can keep
// working synchronously (for example in a blocking spawnSync) and collect the result afterwards.
const HELPER_SOURCE = [
  "const { spawnSync } = require('node:child_process');",
  "const { renameSync, writeFileSync } = require('node:fs');",
  'const [done, binary, ...args] = process.argv.slice(1);',
  "const run = spawnSync(binary, args, { encoding: 'utf8', maxBuffer: 200 * 1024 * 1024, stdio: ['ignore', 'pipe', 'pipe'] });",
  'const stderr = run.error === undefined ? run.stderr : run.error.message;',
  "writeFileSync(done + '.part', JSON.stringify({ status: run.status, stderr }));",
  "renameSync(done + '.part', done);",
].join('\n');
const POLL_MS = 25;

function sleep(milliseconds: number): void {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, milliseconds);
}

function recorded(done: string): EngineRun {
  const text = parseJson(readFileSync(done, 'utf8'));
  const status = fieldOf(text, 'status');
  return {
    status: typeof status === 'number' ? status : undefined,
    stdout: '',
    stderr: String(fieldOf(text, 'stderr') ?? ''),
  };
}

export function startEngine(
  argumentList: readonly string[],
  { binary, environment }: { readonly binary: string; readonly environment: EngineEnvironment },
): EngineHandle {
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
  });
  child.on('error', () => undefined);
  child.unref();
  const started = child.pid !== undefined;
  return () => {
    const deadline = Date.now() + TOOL_RUN_CEILING_MS;
    while (started && !existsSync(done) && Date.now() < deadline) {
      sleep(POLL_MS);
    }
    try {
      return existsSync(done)
        ? recorded(done)
        : { status: undefined, stdout: '', stderr: 'the engine did not finish' };
    } finally {
      rmSync(directory, { recursive: true, force: true });
    }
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
