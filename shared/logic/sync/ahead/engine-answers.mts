import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { findEngine } from '../../../engine/engine-binary.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import { readEngineLinesSync } from '../../../engine/engine-rows.mts';
import { runEngineSync } from '../../../engine/engine-run.mts';
import { requiredSwitchCheck, type Environment } from '../../../processes/environment.mts';
import type { DecisionQuestion } from '../../typed/solver-types.mts';

export const SOLVER_SWITCH = 'NITPICKER_SOLVER_ENGINE';
const TIME_LIMIT_MS = 10 * 60 * 1000;
const SETTLED = new Set(['true', 'false', 'unreachable']);

const checkOptional = requiredSwitchCheck(SOLVER_SWITCH);

const parseLine: (text: string) => { readonly result?: unknown } = JSON.parse;

/** The engine binary that answers solver questions, unless `NITPICKER_SOLVER_ENGINE=off` turns it off. */
export function solverEngine(environment: Environment = engineEnvironment()): string | undefined {
  return environment[SOLVER_SWITCH] === 'off' ? undefined : findEngine(environment);
}

/**
 * Asks the engine solver the questions that want a verdict (not a counterexample, whose text stays Z3's).
 * Returns only the answers the engine settled: `open` is left for Z3, which the run asks through `settled()`.
 */
export function engineAnswers(
  questions: readonly [string, DecisionQuestion][],
  environment: Environment = engineEnvironment(),
): [string, unknown][] {
  if (environment[SOLVER_SWITCH] === 'off') {
    return [];
  }
  const binary = findEngine(environment);
  if (binary === undefined) {
    checkOptional(environment, 'it cannot run');
    return [];
  }
  const asked = questions.filter(([, { explain }]) => !explain);
  if (asked.length === 0) {
    return [];
  }
  const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-solver-'));
  try {
    const input = path.join(folder, 'questions.jsonl');
    const out = path.join(folder, 'answers.jsonl');
    writeFileSync(
      input,
      asked
        .map(([, { conditions, query, options }]) =>
          JSON.stringify({ conditions, query, options }),
        )
        .join('\n') + '\n',
    );
    const { status, stderr } = runEngineSync(['logic-decide', '--in', input, '--out', out], {
      binary,
      timeoutMs: TIME_LIMIT_MS,
    });
    if (status !== 0) {
      checkOptional(environment, `logic-decide ended with ${String(status)}: ${stderr}`);
      return [];
    }
    const answers: [string, unknown][] = [];
    for (const [index, { result }] of [...readEngineLinesSync(out, parseLine)].entries()) {
      const id = asked[index]?.[0];
      if (id !== undefined && typeof result === 'string' && SETTLED.has(result)) {
        answers.push([id, result]);
      }
    }
    return answers;
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
