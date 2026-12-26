import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { cachedValue } from '../../../values/caching/cached-value.mts';
import { fieldOf, parseJson, textOf } from '../../../values/readers.mts';
import type { EngineEnvironment, EngineLaunch } from '../../engine-run.mts';

export const SESSIONS_VARIABLE = 'NITPICKER_ENGINE_SESSIONS';
const READY_FILE = 'session.json';
const FAILED_FILE = 'failed';
const ALIVE_FILE = 'alive';
const STALE_MS = 10_000;
const READY_WAIT_MS = 5000;
const POLL_MS = 25;
const known = new Map<string, { readonly folder: string | undefined }>();
const KEY_LENGTH = 16;
const MODULE_COMMAND = 'java-module';

type SessionOptions = { readonly binary: string; readonly environment: EngineEnvironment };
type SessionSettings = {
  readonly variables: NodeJS.ProcessEnv;
  readonly readyWaitMs?: number;
};
type WaitingOptions = SessionOptions & { readonly readyWaitMs: number };

export function pause(milliseconds: number): void {
  Atomics.wait(
    new Int32Array(new SharedArrayBuffer(Int32Array.BYTES_PER_ELEMENT)),
    0,
    0,
    milliseconds,
  );
}

function folderOf(
  root: string,
  settings: readonly string[],
  environment: EngineEnvironment,
): string {
  const key = createHash('sha256')
    .update(JSON.stringify([settings, process.cwd(), environment['JAVA_HOME']]))
    .digest('hex')
    .slice(0, KEY_LENGTH);
  return path.join(root, key);
}

function markFailed(folder: string): void {
  try {
    writeFileSync(path.join(folder, FAILED_FILE), '');
  } catch (error) {
    process.emitWarning(`engine session marker not written: ${String(error)}`);
  }
}

function start(folder: string, settings: readonly string[], options: SessionOptions): void {
  const child = spawn(options.binary, [...settings, 'session', '--inbox', folder], {
    env: Object.fromEntries(
      Object.entries(options.environment).filter(
        (entry): entry is [string, string] => entry[1] !== undefined,
      ),
    ),
    stdio: 'ignore',
    detached: true,
    windowsHide: true,
  });
  child.on('error', () => {
    markFailed(folder);
  });
  child.unref();
  if (child.pid === undefined) {
    markFailed(folder);
  }
}

function pidOf(folder: string): number | undefined {
  try {
    const pid = fieldOf(parseJson(readFileSync(path.join(folder, READY_FILE), 'utf8')), 'pid');
    return typeof pid === 'number' ? pid : undefined;
  } catch {
    return undefined;
  }
}

export function serving(folder: string): boolean {
  const pid = pidOf(folder);
  if (pid === undefined) {
    return false;
  }
  try {
    process.kill(pid, 0);
    const beat = Number(readFileSync(path.join(folder, ALIVE_FILE), 'utf8'));
    return Date.now() - beat < STALE_MS;
  } catch {
    return false;
  }
}

export function waitUntil(done: () => boolean, timeoutMs: number): boolean {
  const polls = Math.ceil(timeoutMs / POLL_MS);
  return (
    Array.from({ length: polls }).some(() => {
      if (done()) {
        return true;
      }
      pause(POLL_MS);
      return false;
    }) || done()
  );
}

function ready(folder: string, readyWaitMs: number): boolean {
  const readyFile = path.join(folder, READY_FILE);
  const failedFile = path.join(folder, FAILED_FILE);
  waitUntil(() => existsSync(readyFile) || existsSync(failedFile), readyWaitMs);
  if (!existsSync(readyFile)) {
    if (!existsSync(failedFile)) {
      markFailed(folder);
    }
    return false;
  }
  return serving(folder);
}

function created(folder: string): boolean {
  try {
    mkdirSync(folder);
    return true;
  } catch {
    return false;
  }
}

function sessionFolder(
  root: string,
  settings: readonly string[],
  options: WaitingOptions,
): string | undefined {
  const folder = folderOf(root, settings, options.environment);
  if (created(folder)) {
    start(folder, settings, options);
  }
  return ready(folder, options.readyWaitMs) ? folder : undefined;
}

export function hasSessions(variables: NodeJS.ProcessEnv = process.env): boolean {
  return (variables[SESSIONS_VARIABLE] ?? '') !== '';
}

export function sessionFor(
  settings: readonly string[],
  options: SessionOptions,
  { variables, readyWaitMs = READY_WAIT_MS }: SessionSettings,
): string | undefined {
  const root = variables[SESSIONS_VARIABLE];
  if (root === undefined || root === '') {
    return undefined;
  }
  const key = folderOf(root, settings, options.environment);
  return cachedValue(known, key, () => ({
    folder: sessionFolder(root, settings, { ...options, readyWaitMs }),
  })).folder;
}

export function sessionLaunch(
  launch: EngineLaunch,
  variables: NodeJS.ProcessEnv = process.env,
  readyWaitMs: number = READY_WAIT_MS,
): EngineLaunch {
  if (!hasSessions(variables)) {
    return launch;
  }
  return (argumentList, options) => {
    const at = argumentList.indexOf(MODULE_COMMAND);
    if (at < 0 || at !== argumentList.length - 2) {
      return launch(argumentList, options);
    }
    const settings = argumentList.slice(0, at);
    const folder = sessionFor(settings, options, { variables, readyWaitMs });
    return folder === undefined
      ? launch(argumentList, options)
      : launch(
          [...settings, MODULE_COMMAND, '--session', folder, textOf(argumentList[at + 1])],
          options,
        );
  };
}
