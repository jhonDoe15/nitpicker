import { spendRun } from './budget.mts';
import { aheadAnswers, isDecided } from './ahead-answers.mts';
import { engineAnswers } from './engine-answers.mts';
import type {
  CounterexampleOptions,
  DecideSyncOptions,
  DecisionQuestion,
  SolverBudget,
  SolverOptions,
} from '../typed/solver-types.mts';
import type { Term } from '../typed/term-types.mts';
import type { Finding } from '../../values/findings.mts';

const MAX_ANSWERS = 20_000;

export const PLAIN_OPTIONS: SolverOptions = {
  sameCalls: false,
  integers: false,
  nonZeroDivisors: false,
};

function rememberedAnswers() {
  const known = new Map<string, string>();
  return {
    find: (id: string) => known.get(id),
    keep(id: string, answer: string | undefined) {
      if (answer !== undefined && known.size < MAX_ANSWERS) {
        known.set(id, answer);
      }
    },
  };
}

const answers = rememberedAnswers();
const ahead = aheadAnswers();

function settled(id: string, request: DecisionQuestion): string | undefined {
  const [result] = ahead.has(id) ? [ahead.find(id)] : engineAnswers([request]);
  answers.keep(id, result);
  return result;
}

function noted(id: string, request: DecisionQuestion): string | undefined {
  if (!ahead.has(id)) {
    ahead.note(id, request);
  }
  return ahead.find(id);
}

function answered(request: DecisionQuestion, budget: SolverBudget | undefined): string | undefined {
  const id = JSON.stringify(request);
  const known = answers.find(id);
  if (known !== undefined) {
    return known;
  }
  if (!spendRun(budget)) {
    return undefined;
  }
  return ahead.isNoting() ? noted(id, request) : settled(id, request);
}

export function noteQuestions(
  run: () => unknown,
  { keepSettled }: { readonly keepSettled: boolean },
): [string, DecisionQuestion][] {
  return ahead.noted(run, keepSettled);
}

export function answerAhead(found: Iterable<[string, string | undefined]>): void {
  ahead.keep(found);
}

export function settledAhead(key: object, run: () => Finding[]): Finding[] {
  return ahead.settledOr(key, run);
}

export function forgetAnswersAhead(): void {
  ahead.forget();
}

export function isNoting(): boolean {
  return ahead.isNoting();
}

export function decideSync(
  conditions: readonly Term[],
  query: Term,
  { budget, ...options }: DecideSyncOptions = {},
): string {
  return (
    answered(
      { explain: false, conditions, query, options: { ...PLAIN_OPTIONS, ...options } },
      budget,
    ) ?? 'open'
  );
}

/** The values that break the query, or `undefined` when none do or the solver cannot tell. */
export function counterexampleSync(
  conditions: readonly Term[],
  query: Term,
  { budget, ...options }: CounterexampleOptions = {},
): string | undefined {
  const result = answered(
    { explain: true, conditions, query, options: { ...PLAIN_OPTIONS, ...options } },
    budget,
  );
  return isDecided(result) ? result : undefined;
}
