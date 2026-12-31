import { spawn } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { mkdtemp, rm } from 'node:fs/promises';
import { freemem, tmpdir } from 'node:os';
import path from 'node:path';
import { text } from 'node:stream/consumers';
import { once } from 'node:events';
import { isDirectory } from '../../shared/filesystem.mts';
import { messageOf } from '../../shared/values/readers.mts';
import { comparison, FINDING_FILES, runOf, type FindingFiles, type Run } from './compare.mts';
import { ASKED_VARIABLE, askedTasks, recordAskedTasks, stopDaemons } from './gradle.mts';

const SAMPLE_MS = 100;
const RUN_MS = 3_600_000;
const MEGABYTE = 1024 * 1024;
const USAGE =
  'Usage: node scripts/java-runner-compare/cli.mts <Gradle project folder> [--base <ref>]\n';

export type Setting = {
  readonly environment: NodeJS.ProcessEnv;
  readonly nitpicker: string;
  readonly stdout: (text: string) => unknown;
  readonly stderr: (text: string) => unknown;
};

function written(reports: string): FindingFiles {
  return Object.fromEntries(
    FINDING_FILES.map((name) => [name, path.join(reports, name)] as const)
      .filter(([, file]) => existsSync(file))
      .map(([name, file]) => [name, readFileSync(file, 'utf8')]),
  );
}

function sampledMemory(): { readonly stop: () => number } {
  let most = freemem();
  let lost = 0;
  const sampler = setInterval(() => {
    const free = freemem();
    most = Math.max(most, free);
    lost = Math.max(lost, most - free);
  }, SAMPLE_MS);
  return {
    stop: () => {
      clearInterval(sampler);
      return Math.round(lost / MEGABYTE);
    },
  };
}

async function checked(
  project: string,
  selection: readonly string[],
  { environment, nitpicker, stderr }: Setting,
): Promise<Run> {
  stopDaemons(project, environment, stderr);
  const reports = await mkdtemp(path.join(tmpdir(), 'nitpicker-compare-'));
  const memory = sampledMemory();
  try {
    const started = Date.now();
    const child = spawn(
      process.execPath,
      [nitpicker, ...selection, '--quick', '--no-cache', '--json', '--output', reports],
      {
        cwd: project,
        env: { ...environment, [ASKED_VARIABLE]: path.join(reports, 'asked-tasks') },
        stdio: ['ignore', 'pipe', 'pipe'],
        timeout: RUN_MS,
      },
    );
    const closed = once(child, 'close');
    child.on('error', (error) => stderr(`${error.message}\n`));
    child.stderr.on('data', (data: Buffer) => stderr(data.toString('utf8')));
    const result = await text(child.stdout);
    await closed;
    return runOf(result, written(reports), {
      asked: askedTasks(path.join(reports, 'asked-tasks')),
      seconds: (Date.now() - started) / 1000,
      megabytes: memory.stop(),
      ended: child.signalCode ?? `exit code ${String(child.exitCode)}`,
    });
  } finally {
    memory.stop();
    await rm(reports, { recursive: true, force: true });
  }
}

function selectionOf(rest: readonly string[]): readonly string[] | undefined {
  if (rest.length === 0) {
    return ['--all'];
  }
  return rest.length === 2 && rest[0] === '--base' ? rest : undefined;
}

async function compared(
  project: string,
  selection: readonly string[],
  setting: Setting,
): Promise<number> {
  function using(runner: string): Setting {
    return { ...setting, environment: { ...setting.environment, NITPICKER_JAVA_RUNNER: runner } };
  }
  await checked(project, selection, using(''));
  await checked(project, selection, using('own'));
  const tasks = await checked(project, selection, using(''));
  const own = await checked(project, selection, using('own'));
  stopDaemons(project, setting.environment, setting.stderr);
  const { text: said, exit } = comparison(tasks, own);
  setting.stdout(`${said}\n`);
  return exit;
}

/** Checks one project with the Gradle tasks and with the own runner, and says how they differ. */
export async function compareProject(given: readonly string[], setting: Setting): Promise<number> {
  const [folder, ...rest] = given;
  const selection = selectionOf(rest);
  if (folder === undefined || selection === undefined || !isDirectory(folder)) {
    setting.stderr(USAGE);
    return 2;
  }
  try {
    const stopRecording = await recordAskedTasks(setting.environment);
    try {
      return await compared(path.resolve(folder), selection, setting);
    } finally {
      await stopRecording();
    }
  } catch (error) {
    setting.stderr(`${messageOf(error)}\n`);
    return 2;
  }
}
