import { type ChildProcess, spawn } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { findEngine } from '../engine-binary.mts';
import { sessionsTurnedOff } from '../module/session/build-sessions.mts';
import { serving, waitUntil } from '../module/session/session-launch.mts';
import { BINARY_FILE, CHECKS_SESSION_VARIABLE, FAILED_FILE, ready } from './protocol.mts';

const FINISH_FILE = 'finish';
const FINISH_WAIT_MS = 5000;

export type ChecksSession = {
  readonly environment: Readonly<Record<string, string>>;
  readonly close: () => void;
};

const NO_SESSION: ChecksSession = { environment: {}, close: () => undefined };

function presentEntries(environment: NodeJS.ProcessEnv): Record<string, string> {
  return Object.fromEntries(
    Object.entries(environment).filter(
      (entry): entry is [string, string] => entry[1] !== undefined,
    ),
  );
}

function finish(folder: string, child: ChildProcess): void {
  const wasServing = ready(folder);
  writeFileSync(path.join(folder, FINISH_FILE), '');
  if (!wasServing) {
    child.kill();
  }
  if (waitUntil(() => !serving(folder), FINISH_WAIT_MS)) {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function startChecksSession(
  environment: NodeJS.ProcessEnv,
  { fix = false }: { readonly fix?: boolean } = {},
): ChecksSession {
  const binary = findEngine(environment);
  if (fix || binary === undefined || sessionsTurnedOff(environment)) {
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
    rmSync(folder, { recursive: true, force: true });
    return NO_SESSION;
  }
  return {
    environment: { [CHECKS_SESSION_VARIABLE]: folder },
    close: () => {
      finish(folder, child);
    },
  };
}
