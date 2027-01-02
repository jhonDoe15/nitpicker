import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { writeLines } from '../filesystem.mts';
import { runTemporaryFolder } from '../processes/run-folder/run-folder.mts';
import { writePiecesFile } from '../values/json/pieces/pieces-file.mts';
import { findEngine } from './engine-binary.mts';
import { engineEnvironment } from './engine-environment.config.mts';
import { engineSettingOf } from './setting/engine-setting.mts';
import { sharedOrOwnRun } from './checks-session/client.mts';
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
type Launch = {
  readonly environment: Environment;
  readonly binary: string;
  readonly argumentsIn: (folder: string) => readonly string[];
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

type NoEngine = { readonly missing: string; readonly isLost: boolean };
type Located = { readonly binary: string } | NoEngine;

/** The engine that reads the structure of files, or why there is none. */
export function structureEngine(environment: Environment): Located {
  if (environment[SWITCH] === 'off') {
    return { missing: `the structure engine is off (${SWITCH}=off)`, isLost: false };
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkNotRequired(environment, 'there is no engine binary');
    return engineSettingOf(environment) === 'off'
      ? { missing: NO_ENGINE_REASON, isLost: false }
      : { missing: 'the engine was not found, though it is not turned off', isLost: true };
  }
  return { binary };
}

/** Notes why a step has no engine: a run note when it is turned off, a tool error when it got lost on the way. */
export function noteNoEngine(step: NoticeStep, { missing, isLost }: NoEngine): void {
  (isLost ? noteEngineFailure : noteMissingEngine)(step, missing);
}

function ranEngine<Result>(
  command: string,
  launch: Launch,
  read: (out: string) => Result,
): Ran<Result> {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-structure-'));
  try {
    return outputIn(folder, { command, ...launch }, read);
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
  const engine = structureEngine(environment);
  if ('missing' in engine) {
    return undefined;
  }
  const ran = ranEngine(
    command,
    { environment, binary: engine.binary, argumentsIn: fileListArguments(files, flags) },
    read,
  );
  return 'result' in ran ? ran.result : undefined;
}

type Step = {
  readonly environment: Environment;
  readonly step: NoticeStep;
  readonly isEmpty: boolean;
  readonly argumentsIn: Launch['argumentsIn'];
};

function stepOutput<Result>(
  command: string,
  { environment, step, isEmpty, argumentsIn }: Step,
  read: (out: string) => Result,
): Result | typeof UNANSWERED | undefined {
  const engine = structureEngine(environment);
  if ('missing' in engine) {
    noteNoEngine(step, engine);
    return UNANSWERED;
  }
  if (isEmpty) {
    return undefined;
  }
  const ran = ranEngine(command, { environment, binary: engine.binary, argumentsIn }, read);
  if ('result' in ran) {
    return ran.result;
  }
  noteEngineFailure(step, `the engine failed: ${ran.failure}`);
  return UNANSWERED;
}

export function engineStepOutput<Result>(
  command: string,
  { files, environment, flags, step }: Run & { readonly step: NoticeStep },
  read: (out: string) => Result,
): Result | typeof UNANSWERED | undefined {
  const argumentsIn = fileListArguments(files, flags);
  return stepOutput(command, { environment, step, isEmpty: files.length === 0, argumentsIn }, read);
}

export function engineStepLines<Line, Result>(
  command: string,
  {
    lines,
    lineOf = JSON.stringify,
    environment,
    step,
  }: {
    readonly lines: readonly Line[];
    readonly lineOf?: (line: Line) => string;
    readonly environment: Environment;
    readonly step: NoticeStep;
  },
  read: (out: string) => Result,
): Result | typeof UNANSWERED | undefined {
  function argumentsIn(folder: string): string[] {
    const input = path.join(folder, 'in.jsonl');
    writeLines(input, lines, (line) => lineOf(line));
    return ['--in', input];
  }
  return stepOutput(command, { environment, step, isEmpty: lines.length === 0, argumentsIn }, read);
}

function* fileListLines(files: Run['files']): Generator<string> {
  for (const file of files) {
    yield `${file.path}\t${file.display}\n`;
  }
}

export function fileListArguments(
  files: Run['files'],
  flags: readonly string[] = [],
): Launch['argumentsIn'] {
  return (folder) => {
    const list = path.join(folder, 'files.tsv');
    writePiecesFile(list, fileListLines(files));
    return [...flags, '--files', list];
  };
}

function outputIn<Result>(
  folder: string,
  { command, environment, binary, argumentsIn }: Launch & { readonly command: string },
  read: (out: string) => Result,
): Ran<Result> {
  const out = path.join(folder, 'out');
  const { status, stderr } = sharedOrOwnRun([command, ...argumentsIn(folder), '--out', out], {
    binary,
    environment: engineEnvironment(),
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
