import { spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';
import { fieldOf, parseJson } from '../../values/readers.mts';
import { findEngine } from '../engine-binary.mts';
import { type EngineEnvironment, type EngineRun, NOT_FINISHED } from '../engine-run.mts';
import { sessionsTurnedOff } from '../module/session/build-sessions.mts';
import { pause, serving, waitUntil } from '../module/session/session-launch.mts';

export const CHECKS_SESSION_VARIABLE = 'NITPICKER_ENGINE_CHECKS';
const BINARY_FILE = 'binary';
const READY_FILE = 'session.json';
const FAILED_FILE = 'failed';
const FINISH_FILE = 'finish';
const REQUEST_SUFFIX = 'project-checks.json';
const READY_WAIT_MS = 5000;
const FINISH_WAIT_MS = 5000;
const FIRST_POLL_MS = 2;
const LAST_POLL_MS = 25;
const LIVENESS_MS = 500;
let requests = 0;

export type ChecksSession = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => void;
};

const NO_SESSION: ChecksSession = { environment: {}, close: () => undefined };

function presentEntries(environment: NodeJS.ProcessEnv): Record<string, string> {
  return Object.fromEntries(
    Object.entries(environment).filter((entry): entry is [string, string] => entry[1] !== undefined),
  );
}

function finish(folder: string): void {
  writeFileSync(path.join(folder, FINISH_FILE), '');
  if (waitUntil(() => !serving(folder), FINISH_WAIT_MS)) {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function startChecksSession(environment: NodeJS.ProcessEnv): ChecksSession {
  const binary = findEngine(environment);
  if (binary === undefined || sessionsTurnedOff(environment)) {
    return NO_SESSION;
  }
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-checks-session-'));
  writeFileSync(path.join(folder, BINARY_FILE), binary);
  const child = spawn(binary, ['session', '--inbox', folder], {
    env: presentEntries(environment),
    stdio: 'ignore',
    detached: true,
    windowsHide: true,
  });
  child.on('error', () => {
    writeFileSync(path.join(folder, FAILED_FILE), '');
  });
  child.unref();
  if (child.pid === undefined) {
    return NO_SESSION;
  }
  return {
    environment: { [CHECKS_SESSION_VARIABLE]: folder },
    close: () => {
      finish(folder);
    },
  };
}

function ready(folder: string): boolean {
  const readyFile = path.join(folder, READY_FILE);
  const failedFile = path.join(folder, FAILED_FILE);
  waitUntil(() => existsSync(readyFile) || existsSync(failedFile), READY_WAIT_MS);
  if (!existsSync(readyFile) && !existsSync(failedFile) && existsSync(folder)) {
    writeFileSync(failedFile, '');
  }
  return serving(folder);
}

function sessionFolder(environment: EngineEnvironment, binary: string): string | undefined {
  const folder = environment[CHECKS_SESSION_VARIABLE];
  if (folder === undefined || folder === '') {
    return undefined;
  }
  try {
    const opened = readFileSync(path.join(folder, BINARY_FILE), 'utf8') === binary;
    return opened && ready(folder) ? folder : undefined;
  } catch {
    return undefined;
  }
}

function statusIn(answer: string): string {
  return String(fieldOf(parseJson(readFileSync(answer, 'utf8')), 'status'));
}

function answerOf(folder: string, answer: string, deadline: number): EngineRun | undefined {
  let wait = FIRST_POLL_MS;
  let checkAt = Date.now() + LIVENESS_MS;
  while (!existsSync(answer)) {
    if (Date.now() >= deadline) {
      return { status: undefined, stdout: '', stderr: NOT_FINISHED };
    }
    if (Date.now() >= checkAt) {
      if (!serving(folder) && !existsSync(answer)) {
        return undefined;
      }
      checkAt = Date.now() + LIVENESS_MS;
    }
    pause(wait);
    wait = Math.min(wait * 2, LAST_POLL_MS);
  }
  return statusIn(answer) === 'done' ? { status: 0, stdout: '', stderr: '' } : undefined;
}

/**
 * How the run's session answered the `project-checks` call, or undefined when there is none or it
 * could not serve it, so the caller runs the engine itself.
 */
export function answeredBySession(
  environment: EngineEnvironment,
  binary: string,
  files: { readonly steps: string; readonly out: string },
  timeoutMs: number = TOOL_RUN_CEILING_MS,
): EngineRun | undefined {
  const folder = sessionFolder(environment, binary);
  if (folder === undefined) {
    return undefined;
  }
  requests += 1;
  const id = `${String(process.pid)}-${String(requests)}-${String(Date.now())}`;
  const request = path.join(folder, `${id}.${REQUEST_SUFFIX}`);
  const answer = path.join(folder, `${id}.answer.json`);
  try {
    writeFileSync(`${request}.part`, JSON.stringify({ ...files, crashes: environment['NITPICKER_ENGINE_CRASHES'] }));
    renameSync(`${request}.part`, request);
    return answerOf(folder, answer, Date.now() + timeoutMs);
  } catch {
    return undefined;
  } finally {
    rmSync(answer, { force: true });
  }
}
