import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { engineEnvironment } from '../../../../shared/engine/engine-environment.config.mts';
import { startEngine } from '../../../../shared/engine/engine-run.mts';
import {
  fieldOf,
  isPlainObject,
  messageOf,
  parseJson,
} from '../../../../shared/values/readers.mts';
import { isRealPathInside, resolveInside } from '../../../../shared/conventions/read-inside.mts';
import type { ChildLoad } from './project-config-types.mts';
import { HOST_CI_OUTPUT_VARIABLES } from '../../../../core/tooling/host-environment.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../../core/tooling/temporary-files.mts';

const LOAD_TIMEOUT_MS = 60_000;
const RESULT_FILE = 'result.json';
const LOADER_FILE = 'loader.mjs';
const LOADER_MANIFEST = 'package.json';
const MAX_RESULT_MB = 10;
const BYTES_PER_MB = 1024 * 1024;
const MAX_RESULT_BYTES = MAX_RESULT_MB * BYTES_PER_MB;
const REPORT_PREAMBLE = [
  `for (const name of ${JSON.stringify(HOST_CI_OUTPUT_VARIABLES)}) delete process.env[name];`,
  "const { renameSync, writeFileSync } = await import('node:fs');",
  'const [resultFile] = process.argv.splice(1, process.versions.deno === undefined ? 1 : 2).slice(-1);',
  'const report = (payload) => {',
  "  const partial = resultFile + '.partial';",
  '  writeFileSync(partial, JSON.stringify(payload));',
  '  renameSync(partial, resultFile);',
  '  process.exit(0);',
  '};',
  'const failureOf = (error) => {',
  '  if (!(error instanceof Error)) return String(error);',
  '  const cause = error.cause instanceof Error ? [error.cause.message] : [];',
  "  return [error.message, ...cause].join(': ');",
  '};',
];

export function loaderScript(...body: string[]): string {
  return [
    ...REPORT_PREAMBLE,
    'try {',
    ...body.map((line) => `  ${line}`),
    '} catch (error) {',
    '  report({ failure: failureOf(error) });',
    '}',
  ].join('\n');
}

const DEFAULT_EXPORT_SCRIPT = loaderScript(
  "const { pathToFileURL } = await import('node:url');",
  'const loaded = await import(pathToFileURL(process.argv[1]).href);',
  'report({ value: loaded.default ?? null });',
);

function insideProject(projectRoot: string, name: string): string {
  const file = resolveInside(projectRoot, name);
  if (file === undefined || !isRealPathInside(projectRoot, file)) {
    throw new Error(`${name} must stay inside the project`);
  }
  return file;
}

function parsedJson(file: string, name: string): unknown {
  try {
    const parsed: unknown = JSON.parse(readFileSync(file, 'utf8'));
    return parsed;
  } catch (error) {
    throw new Error(`${name} is not valid JSON: ${messageOf(error)}`, { cause: error });
  }
}

function endedReason(result: SpawnSyncReturns<Buffer>): string {
  if (result.error !== undefined) {
    return result.error.message;
  }
  return result.signal === null
    ? `it ended the process with exit code ${String(result.status)}`
    : `it ended the process with ${result.signal}`;
}

function reportedOutcome(
  name: string,
  result: SpawnSyncReturns<Buffer>,
  { resultFile, timeoutMs }: { resultFile: string; timeoutMs: number },
): unknown {
  if (fieldOf(result.error, 'code') === 'ETIMEDOUT') {
    throw new Error(`${name} did not finish loading within ${String(timeoutMs / 1000)} s`);
  }
  if (result.error !== undefined || !existsSync(resultFile)) {
    throw new Error(`${name} could not be loaded: ${endedReason(result)}`);
  }
  if (statSync(resultFile).size > MAX_RESULT_BYTES) {
    throw new Error(`${name} returned more than ${String(MAX_RESULT_MB)} MB of config`);
  }
  return parsedJson(resultFile, `The loaded result of ${name}`);
}

export function loaderArguments(
  { script, args }: Pick<ChildLoad, 'script' | 'args'>,
  directory: string,
  versions: Partial<Record<string, string>> = process.versions,
): string[] {
  const resultFile = path.join(directory, RESULT_FILE);
  if (versions['deno'] === undefined) {
    return ['--no-warnings', '--input-type=module', '--eval', script, resultFile, ...args];
  }
  const loader = path.join(directory, LOADER_FILE);
  writeFileSync(loader, script);
  writeFileSync(path.join(directory, LOADER_MANIFEST), '{"type":"module"}');
  return ['--no-warnings', loader, resultFile, ...args];
}

function spawnedOutcome(
  { timeoutMs, ...load }: ChildLoad & { timeoutMs: number },
  directory: string,
): unknown {
  const { name, projectRoot } = load;
  const resultFile = path.join(directory, RESULT_FILE);
  const result = spawnSync(process.execPath, loaderArguments(load, directory), {
    cwd: projectRoot,
    stdio: 'ignore',
    timeout: timeoutMs,
    killSignal: 'SIGKILL',
  });
  return reportedOutcome(name, result, { resultFile, timeoutMs });
}

function resultFolder(): string {
  return trackTemporaryPath(
    mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-project-config-')),
  );
}

function removeResultFolder(directory: string): void {
  rmSync(directory, { recursive: true, force: true });
  untrackTemporaryPath(directory);
}

/**
 * Starts `loadInChild` beside the caller's own work and returns the wait for its value. The value is `undefined` when
 * the config could not be loaded: `loadInChild` then says why.
 */
export function startInChild({ timeoutMs = LOAD_TIMEOUT_MS, ...load }: ChildLoad): () => unknown {
  const directory = resultFolder();
  const resultFile = path.join(directory, RESULT_FILE);
  const ended = startEngine(loaderArguments(load, directory), {
    binary: process.execPath,
    environment: engineEnvironment(),
    timeoutMs,
    cwd: load.projectRoot,
  });
  return () => {
    try {
      ended();
      return existsSync(resultFile)
        ? fieldOf(parseJson(readFileSync(resultFile, 'utf8')), 'value')
        : undefined;
    } finally {
      removeResultFolder(directory);
    }
  };
}

export function loadInChild({ timeoutMs = LOAD_TIMEOUT_MS, ...load }: ChildLoad): unknown {
  const directory = resultFolder();
  try {
    const outcome = spawnedOutcome({ ...load, timeoutMs }, directory);
    const failure = fieldOf(outcome, 'failure');
    if (failure !== undefined) {
      throw new Error(`${load.name} could not be loaded: ${messageOf(failure)}`);
    }
    return fieldOf(outcome, 'value');
  } finally {
    removeResultFolder(directory);
  }
}

export function readConfigObject(
  projectRoot: string,
  name: string,
  timeoutMs: number = LOAD_TIMEOUT_MS,
): Record<string, unknown> {
  const file = insideProject(projectRoot, name);
  const json = path.extname(name) === '.json';
  const value = json
    ? parsedJson(file, name)
    : loadInChild({ script: DEFAULT_EXPORT_SCRIPT, args: [file], name, projectRoot, timeoutMs });
  if (!isPlainObject(value)) {
    throw new Error(
      `${name} must ${json ? 'contain a JSON object' : 'export an object as its default export'}`,
    );
  }
  return value;
}
