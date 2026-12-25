import type { TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../shared/lists/lists.mts';
import { ELEMENT, type Step } from '../member-steps.mts';
import type { Place } from '../source-modules.mts';

export type Candidate = Place & { readonly awaited: boolean; readonly steps: readonly Step[] };
export type Shape =
  | 'array'
  | 'other'
  | { readonly all: readonly Candidate[] }
  | { readonly first: readonly Candidate[] };

type Seen = ReadonlyMap<TSESTree.Node, ReadonlySet<string>>;
type Trial = {
  readonly pending: readonly Candidate[];
  readonly seen: Seen;
  readonly found: boolean;
};

const MAX_CANDIDATES = 200;

export function shapeOfAll(candidate: Candidate, nodes: readonly TSESTree.Node[]): Shape {
  return nodes.length === 0 ? 'other' : { all: nodes.map((node) => ({ ...candidate, node })) };
}

export function shapeOf(
  candidate: Candidate,
  node: TSESTree.Node | null | undefined,
  steps = candidate.steps,
): Shape {
  return node === null || node === undefined ? 'other' : { all: [{ ...candidate, node, steps }] };
}

export function listShape(candidate: Candidate, items: readonly TSESTree.Node[]): Shape {
  const [step, ...steps] = candidate.steps;
  if (step === undefined) {
    return 'array';
  }
  return step === ELEMENT ? shapeOfAll({ ...candidate, steps }, items) : 'other';
}

function wayOf({ awaited, steps }: Candidate): string {
  return [awaited, ...steps].map(String).join('\0');
}

function trialsAfter(shape: Shape, trial: Trial): Trial[] {
  if (shape === 'other') {
    return [];
  }
  if (shape === 'array') {
    return [{ ...trial, found: true }];
  }
  return 'all' in shape
    ? [{ ...trial, pending: [...shape.all, ...trial.pending] }]
    : shape.first.map((candidate) => ({ ...trial, pending: [candidate, ...trial.pending] }));
}

function nextTrials(trial: Trial, stepFrom: (candidate: Candidate) => Shape): Trial[] {
  const [candidate, ...pending] = trial.pending;
  if (candidate === undefined) {
    return [];
  }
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
  const trials: Trial[] = [{ pending: [start], seen: new Map(), found: false }];
  for (let left = MAX_CANDIDATES; left > 0; left -= 1) {
    const trial = trials.pop();
    if (trial === undefined || trial.pending.length === 0) {
      return trial?.found === true;
    }
    appendAll(trials, nextTrials(trial, stepFrom).reverse());
  }
  return false;
}
