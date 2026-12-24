import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import { serving, SESSIONS_VARIABLE, waitUntil } from './session-launch.mts';
import { insideFolder } from '../../../paths/contained-path.mts';

const SESSIONS_OFF_VARIABLE = 'NITPICKER_NO_ENGINE_SESSIONS';
const FINISH_FILE = 'finish';
const FINISH_WAIT_MS = 30_000;
const PRIVATE_MODE = 0o700;

export type BuildSessions = {
  readonly directory: string;
  readonly stop: () => void;
};

export function stopSessions(directory: string, waitMs: number = FINISH_WAIT_MS): void {
  const folders = existsSync(directory)
    ? readdirSync(directory, { withFileTypes: true }).filter((entry) => entry.isDirectory())
    : [];
  for (const folder of folders) {
    writeFileSync(insideFolder(directory, `${folder.name}/${FINISH_FILE}`, 'session file'), '');
  }
  const finished = waitUntil(
    () => !folders.some((folder) => serving(insideFolder(directory, folder.name, 'session'))),
    waitMs,
  );
  if (finished) {
    rmSync(directory, { recursive: true, force: true });
  }
}

export function sessionsTurnedOff(variables: NodeJS.ProcessEnv): boolean {
  return variables[SESSIONS_OFF_VARIABLE] !== undefined;
}

export function openBuildSessions(
  variables: NodeJS.ProcessEnv = process.env,
): BuildSessions | undefined {
  if (sessionsTurnedOff(variables) || variables[SESSIONS_VARIABLE] !== undefined) {
    return undefined;
  }
  const directory = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-engine-sessions-'));
  mkdirSync(directory, { recursive: true, mode: PRIVATE_MODE });
  variables[SESSIONS_VARIABLE] = directory;
  return {
    directory,
    stop() {
      Reflect.deleteProperty(variables, SESSIONS_VARIABLE);
      stopSessions(directory);
    },
  };
}

export function withBuildSessions<T>(run: (sessions: BuildSessions | undefined) => T): T {
  const sessions = openBuildSessions();
  try {
    return run(sessions);
  } finally {
    sessions?.stop();
  }
}
