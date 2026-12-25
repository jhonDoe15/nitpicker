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

type Ahead = Required<Pick<DecidedAheadOptions, 'decisionWorkers'>> & DecidedAheadOptions;

function answersTo(
  questions: Questions,
  { decisionWorkers, answerFirst }: Ahead,
): [string, unknown][] {
  const first = answerFirst?.(questions) ?? [];
  const known = new Set(first.map(([id]) => id));
  const rest = questions.filter(([id]) => !known.has(id));
  return decisionWorkers >= 2 && rest.length > 0
    ? [...first, ...answeredAhead(rest, decisionWorkers)]
    : first;
}

function newQuestions(run: () => unknown, tried: Set<string>): Questions {
  const questions = noteQuestions(run, { keepSettled: tried.size === 0 }).filter(
    ([id]) => !tried.has(id),
  );
  for (const [id] of questions) {
    tried.add(id);
  }
  return questions;
}

function answerRounds(run: () => unknown, options: Ahead): void {
  const tried = new Set<string>();
  const rounds = [newQuestions(run, tried)];
  for (const questions of rounds) {
    const found = questions.length === 0 ? [] : answersTo(questions, options);
    if (found.length > 0) {
      answerAhead(found);
      rounds.push(newQuestions(run, tried));
    }
  }
}

/**
 * Notes the questions `run` asks and answers them ahead, again and again until an answer leads to no new
 * question, and then runs it once with those answers. `answerFirst` answers first; Z3 (on several threads)
 * answers what it leaves out.
 */
export function decidedAhead<Result>(
  run: () => Result,
  { decisionWorkers = 1, answerFirst }: DecidedAheadOptions = {},
): Result {
  if (isNoting() || (answerFirst === undefined && decisionWorkers < 2)) {
    return run();
  }
  try {
    answerRounds(run, { decisionWorkers, answerFirst });
    return run();
  } finally {
    forgetAnswersAhead();
  }
}
