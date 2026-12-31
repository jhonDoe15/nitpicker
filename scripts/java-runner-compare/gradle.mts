import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, rmSync } from 'node:fs';
import { mkdir, rm, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import path from 'node:path';

const STOP_MS = 60_000;

export const ASKED_VARIABLE = 'NITPICKER_COMPARE_TASKS';

const RECORDER = `def log = System.getenv('${ASKED_VARIABLE}')
if (log != null) {
  new File(log).append(gradle.startParameter.taskNames.join('\\n') + '\\n')
}
`;

function wrapperAbove(project: string): string {
  const parts = project.split(path.sep);
  const wrappers = parts.map((_, above) =>
    path.join(parts.slice(0, parts.length - above).join(path.sep) || path.sep, 'gradlew'),
  );
  return wrappers.find((wrapper) => existsSync(wrapper)) ?? 'gradle';
}

/** Stops the daemons of the project's Gradle version, so that no run starts with a warm one. */
export function stopDaemons(
  project: string,
  environment: NodeJS.ProcessEnv,
  stderr: (text: string) => unknown,
): void {
  const { status } = spawnSync(wrapperAbove(project), ['--stop'], {
    cwd: project,
    env: environment,
    stdio: 'ignore',
    timeout: STOP_MS,
  });
  if (status !== 0) {
    stderr('Could not stop the Gradle daemons: the times and memory may be off\n');
  }
}

/** Makes every Gradle build append the tasks it was asked for to the file a run names, until removed. */
export async function recordAskedTasks(
  environment: NodeJS.ProcessEnv,
): Promise<() => Promise<void>> {
  const home = environment['GRADLE_USER_HOME'] ?? path.join(homedir(), '.gradle');
  const script = path.join(home, 'init.d', `nitpicker-compare-${String(process.pid)}.gradle`);
  await mkdir(path.dirname(script), { recursive: true });
  await writeFile(script, RECORDER);
  function interrupted(signal: NodeJS.Signals): void {
    rmSync(script, { force: true });
    process.kill(process.pid, signal);
  }
  process.once('SIGINT', interrupted).once('SIGTERM', interrupted);
  return async () => {
    process.off('SIGINT', interrupted).off('SIGTERM', interrupted);
    await rm(script, { force: true });
  };
}

export function askedTasks(log: string): readonly string[] {
  return existsSync(log) ? readFileSync(log, 'utf8').split(/\r?\n/u).filter(Boolean) : [];
}
