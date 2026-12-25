import {
  key as untypedKey,
  not as untypedNot,
} from '../../../../../../../../shared/logic/terms.mts';
import type { Term } from '../../../analysis/logic/term-views.mts';
import type { Stage } from '../file-view.mts';

const MOST_STATES = 12;
const MOST_FACTS = 64;
const STAGES: readonly Stage[] = ['open', 'handed', 'answered'];
const PART_STARTS = new Set([undefined, '.', '[', '(']);

export const key: (root: Term) => string = untypedKey;
export const not: (operand: Term) => Term = untypedNot;

export type Fact = {
  readonly term: Term;
  readonly id: string;
  readonly reads: ReadonlySet<string>;
};
export type State = {
  readonly facts: readonly Fact[];
  readonly missing: ReadonlySet<string>;
  readonly absent: ReadonlySet<string>;
  readonly stage: Stage;
};

export const START: State = { facts: [], missing: new Set(), absent: new Set(), stage: 'open' };

export function factOf(term: Term, reads: ReadonlySet<string>): Fact {
  return { term, id: key(term), reads };
}

export function opposite(fact: Fact): Fact {
  return factOf(not(fact.term), fact.reads);
}

export function isPartOf(text: string, whole: string): boolean {
  return text.startsWith(whole) && PART_STARTS.has(text[whole.length]);
}

export function learn(state: State, fact: Fact | undefined): State {
  return fact === undefined || state.facts.some(({ id }) => id === fact.id)
    ? state
    : { ...state, facts: [...state.facts, fact].slice(-MOST_FACTS) };
}

function isWritten(read: string, written: readonly string[]): boolean {
  return written.some((name) => isPartOf(read, name));
}

function withoutWritten(names: ReadonlySet<string>, written: readonly string[]): Set<string> {
  return new Set([...names].filter((name) => !isWritten(name, written)));
}

export function forget(state: State, written: ReadonlySet<string>): State {
  if (written.size === 0) {
    return state;
  }
  const gone = [...written];
  return {
    ...state,
    facts: state.facts.filter(({ reads }) => ![...reads].some((read) => isWritten(read, gone))),
    missing: withoutWritten(state.missing, gone),
    absent: withoutWritten(state.absent, gone),
  };
}

export function handed(states: readonly State[]): readonly State[] {
  return states.map((state) => (state.stage === 'open' ? { ...state, stage: 'handed' } : state));
}

function markOf(state: State): string {
  const facts = state.facts.map(({ id }) => id).toSorted();
  return [state.stage, ...facts, '', ...[...state.missing].toSorted()].join('\n');
}

function common(first: State, second: State): State {
  const ids = new Set(second.facts.map(({ id }) => id));
  return {
    stage: first.stage,
    facts: first.facts.filter(({ id }) => ids.has(id)),
    missing: new Set([...first.missing].filter((name) => second.missing.has(name))),
    absent: new Set([...first.absent].filter((name) => second.absent.has(name))),
  };
}

export function settled(states: readonly State[]): readonly State[] {
  if (states.length < 2) {
    return states;
  }
  const kept = new Map<string, State>();
  for (const state of states) {
    const mark = markOf(state);
    if (!kept.has(mark)) {
      kept.set(mark, state);
    }
  }
  const different = [...kept.values()];
  if (different.length <= MOST_STATES) {
    return different;
  }
  return STAGES.flatMap((stage) => {
    const [first, ...others] = different.filter((state) => state.stage === stage);
    return first === undefined
      ? []
      : [others.reduce((joined, state) => common(joined, state), first)];
  });
}
