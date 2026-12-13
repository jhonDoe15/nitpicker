import { answerAhead, forgetAnswersAhead, isNoting, noteQuestions } from '../decide-sync.mts';
import { engineEnvironment } from '../../../engine/engine-environment.config.mts';
import type { Environment } from '../../../processes/environment.mts';
import { decideAll } from './decide-pool.mts';
import { engineAnswers, solverEngine } from './engine-answers.mts';
import type { DecisionQuestion } from '../../typed/solver-types.mts';

function answeredAhead(
  questions: readonly [string, DecisionQuestion][],
  workers: number,
): [string, unknown][] {
  const results = decideAll(
    questions.map(([, request]) => request),
    { workers },
  );
  return questions
    .map(([id], index): [string, unknown] => [id, results[index]])
    .filter(([, result]) => result !== undefined);
}

/**
 * Runs `run` twice: once to note the questions it asks, once with the answers found ahead. The engine solver
 * answers first; Z3 (on several threads) answers what the engine leaves open and every counterexample question.
 */
export function decidedAhead<Result>(
  run: () => Result,
  {
    decisionWorkers = 1,
    environment = engineEnvironment(),
  }: { readonly decisionWorkers?: number; readonly environment?: Environment } = {},
): Result {
  if (isNoting()) {
    return run();
  }
  if (solverEngine(environment) === undefined && decisionWorkers < 2) {
    return run();
  }
  try {
    const questions = noteQuestions(run, { keepSettled: true });
    const fromEngine = engineAnswers(questions, environment);
    const known = new Set(fromEngine.map(([id]) => id));
    const rest = questions.filter(([id]) => !known.has(id));
    const fromZ3 =
      decisionWorkers >= 2 && rest.length > 0 ? answeredAhead(rest, decisionWorkers) : [];
    answerAhead([...fromEngine, ...fromZ3]);
    return run();
  } finally {
    forgetAnswersAhead();
  }
}
