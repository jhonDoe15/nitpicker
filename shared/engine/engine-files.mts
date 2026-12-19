import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from './engine-binary.mts';
import { runEngineSync } from './engine-run.mts';
import { requiredSwitchCheck, type Environment } from '../processes/environment.mts';
import { NO_ENGINE_REASON, type NoticeStep } from './notices/engine-notices.mts';
import { noteEngineFailure, noteMissingEngine, UNANSWERED } from './notices/notice-scope.mts';

export type ListedFile = { readonly path: string; readonly display: string };

export type { Environment } from '../processes/environment.mts';
type Run = { readonly files: readonly ListedFile[]; readonly environment: Environment };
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

function missingReason(environment: Environment): string | undefined {
  if (environment[SWITCH] === 'off') {
    return `the structure engine is off (${SWITCH}=off)`;
  }
  if (findEngine(environment) === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
    return NO_ENGINE_REASON;
  }
  return undefined;
}

function ranEngine<Result>(
  command: string,
  run: Run & { readonly binary: string },
  read: (out: string) => Result,
): Ran<Result> {
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-structure-'));
  try {
    return outputIn(folder, { command, ...run }, read);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

export function engineOutput<Result>(
  command: string,
  { files, environment }: Run,
  read: (out: string) => Result,
): Result | undefined {
  if (files.length === 0 || missingReason(environment) !== undefined) {
    return undefined;
  }
  const binary = findEngine(environment) ?? '';
  const ran = ranEngine(command, { files, environment, binary }, read);
  return 'result' in ran ? ran.result : undefined;
}

export function engineStepOutput<Result>(
  command: string,
  { files, environment, step }: Run & { readonly step: NoticeStep },
  read: (out: string) => Result,
): Result | typeof UNANSWERED | undefined {
  const missing = missingReason(environment);
  if (missing !== undefined) {
    noteMissingEngine(step, missing);
    return UNANSWERED;
  }
  if (files.length === 0) {
    return undefined;
  }
  const binary = findEngine(environment) ?? '';
  const ran = ranEngine(command, { files, environment, binary }, read);
  if ('result' in ran) {
    return ran.result;
  }
  noteEngineFailure(step, `the engine failed: ${ran.failure}`);
  return UNANSWERED;
}

function outputIn<Result>(
  folder: string,
  {
    command,
    files,
    environment,
    binary,
  }: Run & { readonly command: string; readonly binary: string },
  read: (out: string) => Result,
): Ran<Result> {
  const list = path.join(folder, 'files.tsv');
  const out = path.join(folder, 'out');
  writeFileSync(list, files.map((file) => `${file.path}\t${file.display}\n`).join(''));
  const { status, stderr } = runEngineSync([command, '--files', list, '--out', out], {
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
