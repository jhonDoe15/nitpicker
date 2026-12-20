import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment, EngineLaunch } from '../../engine-run.mts';

export const SESSIONS_VARIABLE = 'NITPICKER_ENGINE_SESSIONS';
export const READY_FILE = 'session.json';
export const FAILED_FILE = 'failed';
const READY_WAIT_MS = 5000;
const POLL_MS = 25;
const MODULE_COMMAND = 'java-module';

type SessionOptions = { readonly binary: string; readonly environment: EngineEnvironment };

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
    .slice(0, 16);
  return path.join(root, key);
}

function markFailed(folder: string): void {
  try {
    writeFileSync(path.join(folder, FAILED_FILE), '');
  } catch {
    return;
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
  child.on('exit', () => {
    if (!existsSync(path.join(folder, READY_FILE))) {
      markFailed(folder);
    }
  });
  child.unref();
  if (child.pid === undefined) {
    markFailed(folder);
  }
}

function ready(folder: string): boolean {
  const deadline = Date.now() + READY_WAIT_MS;
  while (!existsSync(path.join(folder, READY_FILE))) {
    if (existsSync(path.join(folder, FAILED_FILE)) || Date.now() >= deadline) {
      return false;
    }
    pause(POLL_MS);
  }
  return true;
}

function created(folder: string): boolean {
  try {
    mkdirSync(folder);
    return true;
  } catch {
    return false;
  }
}

/**
 * The inbox of the session that serves calls with these build-wide settings, started by the first call that
 * needs it (one per distinct settings, working folder and `JAVA_HOME`, because the engine serves only callers whose
 * fingerprint is its own). Undefined when the session does not come up, so the call runs in a process of its own.
 */
export function sessionFolder(
  root: string,
  settings: readonly string[],
  options: SessionOptions,
): string | undefined {
  const folder = folderOf(root, settings, options.environment);
  if (created(folder)) {
    start(folder, settings, options);
  }
  return ready(folder) ? folder : undefined;
}

/**
 * A launch that hands each `java-module` request to the build session of its settings, when the build has a
 * sessions folder (`NITPICKER_ENGINE_SESSIONS`). The engine runs the request itself when the session is missing,
 * dead or answers that it could not serve it, so every other call, and every call of a build without sessions,
 * goes to `launch` as it came.
 */
export function sessionLaunch(
  launch: EngineLaunch,
  variables: NodeJS.ProcessEnv = process.env,
): EngineLaunch {
  const root = variables[SESSIONS_VARIABLE];
  if (root === undefined || root === '') {
    return launch;
  }
  const known = new Map<string, string | undefined>();
  return (argumentList, options) => {
    const at = argumentList.indexOf(MODULE_COMMAND);
    if (at < 0 || at !== argumentList.length - 2) {
      return launch(argumentList, options);
    }
    const settings = argumentList.slice(0, at);
    const key = folderOf(root, settings, options.environment);
    if (!known.has(key)) {
      known.set(key, sessionFolder(root, settings, options));
    }
    const folder = known.get(key);
    return folder === undefined
      ? launch(argumentList, options)
      : launch(
          [...settings, MODULE_COMMAND, '--session', folder, argumentList[at + 1] ?? ''],
          options,
        );
  };
}
