import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { pause, READY_FILE, SESSIONS_VARIABLE } from './session-launch.mts';

export const SESSIONS_OFF_VARIABLE = 'NITPICKER_NO_ENGINE_SESSIONS';
const FINISH_FILE = 'finish';
const FINISH_WAIT_MS = 30_000;
const POLL_MS = 50;

export type BuildSessions = {
  /** The folder every session of the build lives in, as `-Pnitpicker.engineSessions` hands it to Gradle. */
  readonly directory: string;
  /** Tells every session to finish, waits for them, and removes the folder. */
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
    folders.some((folder) => existsSync(path.join(directory, folder.name, READY_FILE)))
  ) {
    pause(POLL_MS);
  }
  rmSync(directory, { recursive: true, force: true });
}

/**
 * Opens the folder the build's engine sessions live in, and exports it to this process so the calls it makes
 * (the Maven module runner) reach it. The sessions start when the first call needs them. Undefined when the
 * build is already inside a sessions folder or `NITPICKER_NO_ENGINE_SESSIONS` is set.
 */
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
