import type { DecisionQuestion } from '../typed/solver-types.mts';
import type { Finding } from '../../values/findings.mts';

const UNDECIDED = new Set<unknown>([undefined, 'open', 'none']);

type Noting = { noting: boolean; settling: boolean; notes: string[] };

type AheadAnswers = {
  isNoting: () => boolean;
  find: (id: string) => unknown;
  note: (id: string, request: DecisionQuestion) => void;
  noted: (run: () => unknown, keepSettled: boolean) => [string, DecisionQuestion][];
  settledOr: (key: object, run: () => Finding[]) => Finding[];
  keep: (found: Iterable<[string, unknown]>) => void;
  forget: () => void;
};

function partAnswers(
  state: Noting,
  known: ReadonlyMap<string, unknown>,
): Pick<AheadAnswers, 'settledOr' | 'forget'> {
  const settledParts = new Map<object, Finding[]>();
  const partQuestions = new Map<object, readonly string[]>();
  function asksNothingNew(key: object): boolean {
    const earlier = partQuestions.get(key);
    return state.noting && earlier?.every((id) => UNDECIDED.has(known.get(id))) === true;
  }
  return {
    settledOr(key, run) {
      const kept = settledParts.get(key);
      if (kept !== undefined) {
        return kept;
      }
      if (asksNothingNew(key)) {
        return [];
      }
      const before = state.notes.length;
      const result = run();
      const questions = state.notes.slice(before);
      if (state.settling && questions.length === 0) {
        settledParts.set(key, result);
      } else if (state.noting) {
        partQuestions.set(key, questions);
      }
      return result;
    },
    forget() {
      settledParts.clear();
      partQuestions.clear();
    },
  };
}

export function aheadAnswers(): AheadAnswers {
  const known = new Map<string, unknown>();
  const asked = new Map<string, DecisionQuestion>();
  const state: Noting = { noting: false, settling: false, notes: [] };
  const parts = partAnswers(state, known);
  return {
    isNoting: () => state.noting,
    find: (id) => known.get(id),
    note(id, request) {
      state.notes.push(id);
      asked.set(id, request);
    },
    noted(run, keepSettled) {
      state.noting = true;
      state.settling = keepSettled;
      try {
        run();
        return [...asked];
      } finally {
        state.noting = false;
        state.settling = false;
        state.notes = [];
        asked.clear();
      }
    },
    settledOr: parts.settledOr,
    keep(found) {
      for (const [id, result] of found) {
        known.set(id, result);
      }
    },
    forget() {
      known.clear();
      parts.forget();
    },
  };
}
