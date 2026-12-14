import { answerAhead, forgetAnswersAhead, isNoting, noteQuestions } from '../decide-sync.mts';
import { decideAll } from './decide-pool.mts';
import type { DecisionQuestion } from '../../typed/solver-types.mts';

type Questions = readonly [string, DecisionQuestion][];

/** Answers questions before Z3 does and returns only the ones it settled (the engine solver). */
export type AnswerFirst = (questions: Questions) => [string, unknown][];

export type DecidedAheadOptions = {
  readonly decisionWorkers?: number;
  readonly answerFirst?: AnswerFirst | undefined;
};

function answeredAhead(questions: Questions, workers: number): [string, unknown][] {
  const results = decideAll(
    questions.map(([, request]) => request),
    { workers },
  );
  return questions
    .map(([id], index): [string, unknown] => [id, results[index]])
    .filter(([, result]) => result !== undefined);
}

/**
 * Runs `run` twice: once to note the questions it asks, once with the answers found ahead.
 * `answerFirst` answers first; Z3 (on several threads) answers what it leaves out.
 */
export function decidedAhead<Result>(
  run: () => Result,
  { decisionWorkers = 1, answerFirst }: DecidedAheadOptions = {},
): Result {
  if (isNoting() || (answerFirst === undefined && decisionWorkers < 2)) {
    return run();
  }
  try {
    const questions = noteQuestions(run, { keepSettled: true });
    const first = answerFirst?.(questions) ?? [];
    const known = new Set(first.map(([id]) => id));
    const rest = questions.filter(([id]) => !known.has(id));
    const fromZ3 =
      decisionWorkers >= 2 && rest.length > 0 ? answeredAhead(rest, decisionWorkers) : [];
    answerAhead([...first, ...fromZ3]);
    return run();
  } finally {
    forgetAnswersAhead();
  }
}
