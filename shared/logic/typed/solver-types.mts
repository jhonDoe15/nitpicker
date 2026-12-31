import type { Term } from './term-types.mts';

export type SolverOptions = {
  readonly sameCalls: boolean;
  readonly integers: boolean;
  readonly nonZeroDivisors: boolean;
};

export type DecisionQuestion = {
  readonly explain: boolean;
  readonly conditions: readonly Term[];
  readonly query: Term;
  readonly options: SolverOptions;
};
