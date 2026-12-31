import { engineAnswers, isDecided, PLAIN_OPTIONS } from '../sync/engine-answers.mts';
import type { SolverOptions } from '../typed/solver-types.mts';
import type { Term } from '../typed/term-types.mts';

function answered(
  explain: boolean,
  [conditions, query]: readonly [readonly Term[], Term],
  options: Partial<SolverOptions>,
): string | undefined {
  return engineAnswers([
    { explain, conditions, query, options: { ...PLAIN_OPTIONS, ...options } },
  ])[0];
}

/** The verdict of the engine's solver on one question. */
export function decide(
  conditions: readonly Term[],
  query: Term,
  options: Partial<SolverOptions> = {},
): string | undefined {
  return answered(false, [conditions, query], options);
}

/** The values that break the query, or `undefined` when none do or the solver cannot tell. */
export function counterexample(
  conditions: readonly Term[],
  query: Term,
  options: Partial<SolverOptions> = {},
): string | undefined {
  const answer = answered(true, [conditions, query], options);
  return isDecided(answer) ? answer : undefined;
}
