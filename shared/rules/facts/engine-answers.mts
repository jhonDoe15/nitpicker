import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../engine/engine-rows.mts';
import { runEngineSync } from '../../engine/engine-run.mts';
import { requiredSwitchCheck, type Environment } from '../../processes/environment.mts';
import type { DecisionQuestion } from '../../logic/typed/solver-types.mts';

const SOLVER_SWITCH = 'NITPICKER_SOLVER_ENGINE';
const TIME_LIMIT_MS = 10 * 60 * 1000;
const SETTLED = new Set(['true', 'false', 'unreachable']);

const checkOptional = requiredSwitchCheck(SOLVER_SWITCH);

const parseLine: (text: string) => { readonly result?: unknown } = JSON.parse;

type Questions = readonly [string, DecisionQuestion][];

function questionLine([, { conditions, query, options }]: Questions[number]): string {
  return JSON.stringify({ conditions, query, options });
}

/** Answer line N belongs to question N; only the settled answers are kept. */
function settledAnswers(file: string, asked: Questions): [string, unknown][] {
  const answers: [string, unknown][] = [];
  for (const [index, { result }] of [...readEngineLinesSync(file, parseLine)].entries()) {
    const id = asked[index]?.[0];
    if (id !== undefined && typeof result === 'string' && SETTLED.has(result)) {
      answers.push([id, result]);
    }
  }
  return answers;
}

/**
 * Asks the engine solver the questions that want a verdict (not a counterexample, whose text
 * stays Z3's). Returns only the answers the engine settled: `open` is left for Z3.
 */
function engineAnswers(
  questions: Questions,
  binary: string,
  environment: Environment,
): [string, unknown][] {
  const asked = questions.filter(([, { explain }]) => !explain);
  if (asked.length === 0) {
    return [];
  }
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-solver-'));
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
    return settledAnswers(out, asked);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

/**
 * The engine solver as `decidedAhead`'s `answerFirst`, or undefined when
 * `NITPICKER_SOLVER_ENGINE=off` or no engine is found (which fails when the switch is `required`).
 */
export function solverAnswers(
  environment: Environment = engineEnvironment(),
): ((questions: Questions) => [string, unknown][]) | undefined {
  if (environment[SOLVER_SWITCH] === 'off') {
    return undefined;
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkOptional(environment, 'it cannot run');
    return undefined;
  }
  return (questions) => engineAnswers(questions, binary, environment);
}
