import type { TSESTree } from '@typescript-eslint/utils';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { ELEMENT, type Step } from '../member-steps.mts';
import type { Place } from '../source-modules.mts';

export const OTHER = 'other';

export type Candidate = Place & { readonly awaited: boolean; readonly steps: readonly Step[] };
export type Shape =
  | 'array'
  | typeof OTHER
  | { readonly all: readonly Candidate[] }
  | { readonly first: readonly Candidate[] };

type Seen = ReadonlyMap<TSESTree.Node, ReadonlySet<string>>;
type Trial = {
  readonly pending: readonly Candidate[];
  readonly seen: Seen;
  readonly found: boolean;
};

type Search = { readonly trials: readonly Trial[]; readonly left: number };

const MAX_CANDIDATES = 200;

export function shapeOfAll(candidate: Candidate, nodes: readonly TSESTree.Node[]): Shape {
  return nodes.length === 0 ? OTHER : { all: nodes.map((node) => ({ ...candidate, node })) };
}

export function shapeOf(
  candidate: Candidate,
  node: TSESTree.Node | undefined,
  steps = candidate.steps,
): Shape {
  return node === undefined ? OTHER : { all: [{ ...candidate, node, steps }] };
}

export function listShape(candidate: Candidate, items: readonly TSESTree.Node[]): Shape {
  const [step, ...steps] = candidate.steps;
  if (step === undefined) {
    return 'array';
  }
  return step === ELEMENT ? shapeOfAll({ ...candidate, steps }, items) : OTHER;
}

function wayOf({ awaited, steps }: Candidate): string {
  return [awaited, ...steps].map(String).join('\0');
}

function trialsAfter(shape: Shape, trial: Trial): Trial[] {
  if (shape === OTHER) {
    return [];
  }
  if (shape === 'array') {
    return [{ ...trial, found: true }];
  }
  return 'all' in shape
    ? [{ ...trial, pending: [...shape.all, ...trial.pending] }]
    : shape.first.map((candidate) => ({ ...trial, pending: [candidate, ...trial.pending] }));
}

function nextTrials(
  trial: Trial,
  candidate: Candidate,
  stepFrom: (candidate: Candidate) => Shape,
): Trial[] {
  const pending = trial.pending.slice(1);
  const { node } = candidate;
  const way = wayOf(candidate);
  const ways = trial.seen.get(node) ?? new Set();
  if (ways.has(way)) {
    return [{ ...trial, pending }];
  }
  const seen = new Map(trial.seen).set(node, new Set([...ways, way]));
  return trialsAfter(stepFrom(candidate), { ...trial, pending, seen });
}

export function isEveryWayArray(
  start: Candidate,
  stepFrom: (candidate: Candidate) => Shape,
): boolean {
  const first: Search = {
    trials: [{ pending: [start], seen: new Map(), found: false }],
    left: MAX_CANDIDATES,
  };
  const last = chainOf(first, ({ trials: [trial, ...others], left }) => {
    const candidate = trial?.pending[0];
    return trial === undefined || candidate === undefined || left === 0
      ? undefined
      : { trials: [...nextTrials(trial, candidate, stepFrom), ...others], left: left - 1 };
  }).at(-1);
  const trial = last?.trials[0];
  return trial?.found === true && trial.pending.length === 0;
}
