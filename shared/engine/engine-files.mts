import { closeSync, mkdtempSync, openSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../processes/run-folder/run-folder.mts';
import { writePieces } from '../values/json/pieces/json-pieces.mts';
import { findEngine } from './engine-binary.mts';
import { runEngineSync } from './engine-run.mts';
import { requiredSwitchCheck, type Environment } from '../processes/environment.mts';
import { NO_ENGINE_REASON, type NoticeStep } from './notices/engine-notices.mts';
import { noteEngineFailure, noteMissingEngine, UNANSWERED } from './notices/notice-scope.mts';

export type ListedFile = { readonly path: string; readonly display: string };

export type { Environment } from '../processes/environment.mts';
type Run = {
  readonly files: readonly ListedFile[];
  readonly environment: Environment;
  readonly flags?: readonly string[] | undefined;
};
type Ran<Result> = { readonly result: Result } | { readonly failure: string };

const TIME_LIMIT_MS = 30 * 60 * 1000;
const SWITCH = 'NITPICKER_STRUCTURE_ENGINE';
const LIST_BREAKS = /[\t\n\r]/u;

export function isListable({ path: file, display }: ListedFile): boolean {
  return !(LIST_BREAKS.test(file) || LIST_BREAKS.test(display));
}

const checkNotRequired = requiredSwitchCheck(SWITCH);

function failedRun<Result>(
  environment: Environment,
  failure: string,
  cause?: unknown,
): Ran<Result> {
  checkNotRequired(environment, failure, cause);
  return { failure };
}

function readOutput<Result>(
  out: string,
  read: (out: string) => Result,
  environment: Environment,
): Ran<Result> {
  try {
    return { result: read(out) };
  } catch (error) {
    return failedRun(environment, `its output could not be read: ${String(error)}`, error);
  }
}

type Located = { readonly binary: string } | { readonly missing: string };

function located(environment: Environment): Located {
  if (environment[SWITCH] === 'off') {
    return { missing: `the structure engine is off (${SWITCH}=off)` };
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
    return { missing: NO_ENGINE_REASON };
  }
  return { binary };
}

function ranEngine<Result>(
  command: string,
  run: Run & { readonly binary: string },
  read: (out: string) => Result,
): Ran<Result> {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-structure-'));
  try {
    return outputIn(folder, { command, ...run }, read);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function engineOutput<Result>(
  command: string,
  { files, environment, flags }: Run,
  read: (out: string) => Result,
): Result | undefined {
  if (files.length === 0) {
    return undefined;
  }
  const engine = located(environment);
  if ('missing' in engine) {
    return undefined;
  }
  const ran = ranEngine(command, { files, environment, flags, binary: engine.binary }, read);
  return 'result' in ran ? ran.result : undefined;
}

export function engineStepOutput<Result>(
  command: string,
  { files, environment, flags, step }: Run & { readonly step: NoticeStep },
  read: (out: string) => Result,
): Result | typeof UNANSWERED | undefined {
  const engine = located(environment);
  if ('missing' in engine) {
    noteMissingEngine(step, engine.missing);
    return UNANSWERED;
  }
  if (files.length === 0) {
    return undefined;
  }
  const ran = ranEngine(command, { files, environment, flags, binary: engine.binary }, read);
  if ('result' in ran) {
    return ran.result;
  }
  noteEngineFailure(step, `the engine failed: ${ran.failure}`);
  return UNANSWERED;
}

function* fileListLines(files: Run['files']): Generator<string> {
  for (const file of files) {
    yield `${file.path}\t${file.display}\n`;
  }
}

function writeFileList(list: string, files: Run['files']): void {
  const handle = openSync(list, 'w');
  try {
    writePieces(fileListLines(files), (text) => {
      writeFileSync(handle, text);
    });
  } finally {
    closeSync(handle);
  }
}

function outputIn<Result>(
  folder: string,
  {
    command,
    files,
    environment,
    flags = [],
    binary,
  }: Run & { readonly command: string; readonly binary: string },
  read: (out: string) => Result,
): Ran<Result> {
  const list = path.join(folder, 'files.tsv');
  const out = path.join(folder, 'out');
  writeFileList(list, files);
  const { status, stderr } = runEngineSync([command, ...flags, '--files', list, '--out', out], {
    binary,
    timeoutMs: TIME_LIMIT_MS,
  });
  if (status !== 0) {
    return failedRun(
      environment,
      `${command} ended with status ${String(status)}: ${stderr.trim()}`,
    );
  }
  return readOutput(out, read, environment);
}
