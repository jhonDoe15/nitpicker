import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pause, serving, SESSIONS_VARIABLE } from './session-launch.mts';

export const SESSIONS_OFF_VARIABLE = 'NITPICKER_NO_ENGINE_SESSIONS';
const FINISH_FILE = 'finish';
const FINISH_WAIT_MS = 30_000;
const POLL_MS = 50;

export type BuildSessions = {
  readonly directory: string;
  readonly stop: () => void;
};

export function stopSessions(directory: string): void {
  const folders = existsSync(directory)
    ? readdirSync(directory, { withFileTypes: true }).filter((entry) => entry.isDirectory())
    : [];
  for (const folder of folders) {
    writeFileSync(path.join(directory, folder.name, FINISH_FILE), '');
  }
  const deadline = Date.now() + FINISH_WAIT_MS;
  while (
    Date.now() < deadline &&
    folders.some((folder) => serving(path.join(directory, folder.name)))
  ) {
    pause(POLL_MS);
  }
  rmSync(directory, { recursive: true, force: true });
}

export function openBuildSessions(
  variables: NodeJS.ProcessEnv = process.env,
): BuildSessions | undefined {
  if (
    variables[SESSIONS_OFF_VARIABLE] !== undefined ||
    variables[SESSIONS_VARIABLE] !== undefined
  ) {
    return undefined;
  }
  const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-engine-sessions-'));
  mkdirSync(directory, { recursive: true, mode: 0o700 });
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
