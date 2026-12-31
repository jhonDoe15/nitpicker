import { mkdirSync, mkdtempSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { writeLines } from '../../filesystem.mts';
import { TOOL_RUN_CEILING_MS } from '../../processes/deadlines.mts';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { removeQuietly } from '../../values/cleanup/remove-quietly.mts';
import { readJson } from '../../values/json/json-read.mts';
import { answeredBySession } from '../checks-session/checks-session.mts';
import { fieldOf, optionalText, textOf } from '../../values/readers.mts';
import { findEngine } from '../engine-binary.mts';
import {
  type EngineEnvironment,
  type EngineHooks,
  NOT_FOUND,
  runEngineSync,
} from '../engine-run.mts';
import { readEngineLinesSync } from '../engine-rows.mts';
import type { EngineAnswer } from './engine-facts.mts';

const COMMAND = 'project-checks';

/** One command of a run of the engine that answers several. */
export type EngineQuestion = {
  readonly command: readonly string[];
  /** The further arguments. The files they name go into the folder. */
  readonly argumentsIn: (folder: string) => readonly string[];
  /** Reads the file that the command writes. */
  readonly read: (answer: string) => unknown;
};

type ProjectFiles = { readonly projectRoot: string; readonly files: readonly string[] };

/** Asks a command about files of the project. Its answer is one JSON value. */
export function filesQuestion(
  command: readonly string[],
  { projectRoot, files }: ProjectFiles,
): EngineQuestion {
  return {
    command,
    argumentsIn: (folder) => {
      const listed = path.join(folder, 'files');
      writeLines(listed, files, (file) => file);
      return ['--project', projectRoot, '--files', listed];
    },
    read: (answer) => readJson(answer).value,
  };
}

const parseLine: (text: string) => unknown = JSON.parse;

/** Asks a command that takes and gives a JSON value a line about files of the project. */
export function linesQuestion(
  command: readonly string[],
  { projectRoot, files }: ProjectFiles,
): EngineQuestion {
  return {
    command,
    argumentsIn: (folder) => {
      const listed = path.join(folder, 'files');
      writeLines(listed, files, (file) => JSON.stringify(file));
      return ['--project', projectRoot, '--in', listed];
    },
    read: (answer) => [...readEngineLinesSync(answer, parseLine)],
  };
}

function endedAs(line: string): EngineAnswer['ended'] {
  const stopped = parseLine(line);
  const status = stopped === null ? 0 : Number(fieldOf(stopped, 'status'));
  return { status, stdout: '', stderr: optionalText(fieldOf(stopped, 'line')) ?? '' };
}

/** Answers the questions in one run of the engine, which reads each file of the project once for all of them. */
export function engineAnswers(
  questions: readonly EngineQuestion[],
  environment: EngineEnvironment,
  { run }: EngineHooks = {},
): readonly EngineAnswer[] {
  const binary = findEngine(environment);
  if (binary === undefined || questions.length === 0) {
    return questions.map(() => ({ ended: NOT_FOUND }));
  }
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-design-engine-'));
  try {
    const asked = questions.map(({ command, argumentsIn, read }, at) => {
      const folder = path.join(work, String(at));
      mkdirSync(folder);
      const answer = path.join(folder, 'answer');
      return { step: [...command, ...argumentsIn(folder), '--out', answer], answer, read };
    });
    const steps = path.join(work, 'steps');
    const out = path.join(work, 'ended');
    writeLines(steps, asked, ({ step }) => JSON.stringify(step));
    const call = [COMMAND, '--steps', steps, '--out', out];
    const options = { binary, environment, timeoutMs: TOOL_RUN_CEILING_MS };
    const all =
      run === undefined
        ? (answeredBySession(environment, binary, { steps, out }) ?? runEngineSync(call, options))
        : run(call, options);
    if (all.status !== 0) {
      return asked.map(() => ({ ended: all }));
    }
    const endings = readFileSync(out, 'utf8').split('\n');
    return asked.map(({ answer, read }, at) => {
      const ended = endedAs(textOf(endings[at]));
      return ended.status === 0 ? { value: read(answer), ended } : { ended };
    });
  } finally {
    removeQuietly(work);
  }
}
