import { mkdtempSync, rmSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../processes/run-folder/run-folder.mts';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../engine/engine-rows.mts';
import { runEngineSync } from '../../engine/engine-run.mts';
import { noteFailedEngine, noteMissingEngine } from '../../engine/notices/notice-scope.mts';
import { writeLines } from '../../filesystem.mts';
import { requiredSwitchCheck, type Environment } from '../../processes/environment.mts';
import type { DecisionQuestion, SolverOptions } from '../typed/solver-types.mts';

const SOLVER_SWITCH = 'NITPICKER_SOLVER_ENGINE';
const COMMAND = 'logic-decide';
const TIME_LIMIT_MS = 10 * 60 * 1000;
const SOLVER_STEP = {
  step: 'logic-solver',
  tool: 'structure',
  label: 'another solver',
  unchecked: 'The proofs of near-duplicate that need a solver',
};

export const PLAIN_OPTIONS: SolverOptions = {
  sameCalls: false,
  integers: false,
  nonZeroDivisors: false,
};

const UNDECIDED = new Set<string | undefined>([undefined, 'open', 'none']);

const checkOptional = requiredSwitchCheck(SOLVER_SWITCH);

const parseLine: (text: string) => { readonly result?: unknown } = JSON.parse;

function textAnswers(file: string): string[] {
  return [...readEngineLinesSync(file, parseLine)]
    .map(({ result }) => result)
    .filter((result) => typeof result === 'string');
}

function answersOf(
  questions: readonly DecisionQuestion[],
  binary: string,
  environment: Environment,
): string[] {
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-solver-'));
  try {
    const input = path.join(folder, 'questions.jsonl');
    const out = path.join(folder, 'answers.jsonl');
    writeLines(input, questions, (question) => JSON.stringify(question));
    const end = runEngineSync([COMMAND, '--in', input, '--out', out], {
      binary,
      timeoutMs: TIME_LIMIT_MS,
    });
    const answers = end.status === 0 ? textAnswers(out) : undefined;
    if (answers?.length === questions.length) {
      return answers;
    }
    const stderr =
      answers === undefined
        ? end.stderr
        : `it answered ${String(answers.length)} of ${String(questions.length)} questions`;
    checkOptional(environment, `${COMMAND} ended with ${String(end.status)}: ${stderr}`);
    noteFailedEngine(SOLVER_STEP, COMMAND, { status: end.status, stderr });
    return [];
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/** Whether an answer can change what a rule does: one that is not decided reads like no answer. */
export function isDecided(answer: string | undefined): answer is string {
  return !UNDECIDED.has(answer);
}

/**
 * What the engine's solver answers to each question, in order: a verdict, or for an `explain` question a
 * counterexample or `none`, and `open` for one it cannot settle. An answer is `undefined` when no engine is
 * found or it fails, also by answering only some of the questions, which the run then says in a notice (and
 * which is an error when `NITPICKER_SOLVER_ENGINE` is `required`).
 */
export function engineAnswers(
  questions: readonly DecisionQuestion[],
  environment: Environment = engineEnvironment(),
): (string | undefined)[] {
  if (questions.length === 0) {
    return [];
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkOptional(environment, 'it cannot run');
    noteMissingEngine(SOLVER_STEP);
    return questions.map(() => undefined);
  }
  const answers = answersOf(questions, binary, environment);
  return questions.map((_question, index) => answers[index]);
}
