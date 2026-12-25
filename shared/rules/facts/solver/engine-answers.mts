import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../processes/run-folder/run-folder.mts';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../engine/engine-rows.mts';
import { runEngineSync } from '../../../engine/engine-run.mts';
import { requiredSwitchCheck, type Environment } from '../../../processes/environment.mts';
import type { AnswerFirst } from '../../../logic/sync/ahead/decided-ahead.mts';
import type { DecisionQuestion } from '../../../logic/typed/solver-types.mts';

const SOLVER_SWITCH = 'NITPICKER_SOLVER_ENGINE';
const TIME_LIMIT_MS = 10 * 60 * 1000;
const OPEN = 'open';
const SETTLED = new Set(['true', 'false', 'unreachable']);

const checkOptional = requiredSwitchCheck(SOLVER_SWITCH);

const parseLine: (text: string) => { readonly result?: unknown } = JSON.parse;

type Questions = readonly [string, DecisionQuestion][];

function questionLine([, { explain, conditions, query, options }]: Questions[number]): string {
  return JSON.stringify({ explain, conditions, query, options });
}

function isSettled({ explain }: DecisionQuestion, result: unknown): boolean {
  return typeof result === 'string' && (explain ? result !== OPEN : SETTLED.has(result));
}

function settledAnswersInOrder(file: string, asked: Questions): [string, unknown][] {
  const answers: [string, unknown][] = [];
  for (const [index, { result }] of [...readEngineLinesSync(file, parseLine)].entries()) {
    const question = asked[index];
    if (question !== undefined && isSettled(question[1], result)) {
      answers.push([question[0], result]);
    }
  }
  return answers;
}

function answersFromEngine(
  asked: Questions,
  binary: string,
  environment: Environment,
): [string, unknown][] {
  if (asked.length === 0) {
    return [];
  }
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-solver-'));
  try {
    const input = path.join(folder, 'questions.jsonl');
    const out = path.join(folder, 'answers.jsonl');
    writeFileSync(input, asked.map(questionLine).join('\n') + '\n');
    const { status, stderr } = runEngineSync(['logic-decide', '--in', input, '--out', out], {
      binary,
      timeoutMs: TIME_LIMIT_MS,
    });
    if (status !== 0) {
      checkOptional(environment, `logic-decide ended with ${String(status)}: ${stderr}`);
      return [];
    }
    return settledAnswersInOrder(out, asked);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/**
 * The engine solver as `decidedAhead`'s `answerFirst`: it answers verdict and counterexample questions
 * and returns only the ones it settled, leaving `open` to Z3.
 * Undefined when `NITPICKER_SOLVER_ENGINE=off` or no engine is found (which fails when the switch
 * is `required`).
 */
export function solverAnswers(
  environment: Environment = engineEnvironment(),
): AnswerFirst | undefined {
  if (environment[SOLVER_SWITCH] === 'off') {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkOptional(environment, 'it cannot run');
    return undefined;
  }
  return (questions) => answersFromEngine(questions, binary, environment);
}
