import type { Term } from './term-types.mts';

export type SolverBudget = { readonly spend: () => boolean; readonly remaining: () => number };

export type SolverOptions = {
  readonly sameCalls: boolean;
  readonly integers: boolean;
  readonly nonZeroDivisors: boolean;
};

type Budgeted = { readonly budget?: SolverBudget | undefined };

export type DecideSyncOptions = Budgeted & Partial<Omit<SolverOptions, 'nonZeroDivisors'>>;

export type CounterexampleOptions = Budgeted & Partial<SolverOptions>;

export type DecisionQuestion = {
  readonly explain: boolean;
  readonly conditions: readonly Term[];
  readonly query: Term;
  readonly options: SolverOptions;
};

/** One answer per question, in order: `undefined` when the solver did not run. */
export type AnswerQuestions = (
  questions: readonly DecisionQuestion[],
) => readonly (string | undefined)[];
