import { effectiveSize, scoreOf, type Scored } from './score.mts';

export const BLOCKER_SHARE = 0.5;
const ROUNDS = 200;
const SETTLED = 1e-12;

export type Node = {
  readonly number: number;
  readonly labels: readonly string[];
  readonly blockedBy: readonly number[];
};

export type Ranked = Scored & {
  readonly number: number;
  readonly own: number | undefined;
  readonly boost: number;
};

type Graph = {
  readonly nodes: readonly Node[];
  readonly blockers: ReadonlyMap<number, readonly number[]>;
  readonly own: ReadonlyMap<number, number>;
};

function openBlockersOf(nodes: readonly Node[]): Map<number, number[]> {
  const open = new Set(nodes.map((node) => node.number));
  return new Map(
    nodes.map((node) => [
      node.number,
      [...new Set(node.blockedBy)].filter(
        (blocker) => blocker !== node.number && open.has(blocker),
      ),
    ]),
  );
}

function shareRound(
  graph: Graph,
  boost: ReadonlyMap<number, number>,
  share: number,
): Map<number, number> {
  const next = new Map(graph.nodes.map((node) => [node.number, 0]));
  for (const node of graph.nodes) {
    const list = graph.blockers.get(node.number) ?? [];
    const value = (graph.own.get(node.number) ?? 0) + (boost.get(node.number) ?? 0);
    for (const blocker of list) {
      next.set(blocker, (next.get(blocker) ?? 0) + (share * value) / list.length);
    }
  }
  return next;
}

function largestChange(
  before: ReadonlyMap<number, number>,
  after: ReadonlyMap<number, number>,
): number {
  let largest = 0;
  for (const [number, value] of after) {
    largest = Math.max(largest, Math.abs(value - (before.get(number) ?? 0)));
  }
  return largest;
}

function boosts(graph: Graph, share: number): Map<number, number> {
  let boost = new Map(graph.nodes.map((node) => [node.number, 0]));
  Array.from({ length: ROUNDS }).some(() => {
    const next = shareRound(graph, boost, share);
    const change = largestChange(boost, next);
    boost = next;
    return change < SETTLED;
  });
  return boost;
}

export function rank(nodes: readonly Node[], share = BLOCKER_SHARE): Map<number, Ranked> {
  const scored = new Map(nodes.map((node) => [node.number, scoreOf(node.labels, 0)]));
  const own = new Map([...scored].map(([number, result]) => [number, result.score ?? 0]));
  const blockers = openBlockersOf(nodes);
  const boost = boosts({ nodes, blockers, own }, share);
  const ranked = new Map<number, Ranked>();
  for (const [number, result] of scored) {
    const received = boost.get(number) ?? 0;
    const penalty = effectiveSize(1, blockers.get(number)?.length ?? 0);
    ranked.set(number, {
      number,
      own: result.score,
      boost: received,
      score: result.score === undefined ? undefined : result.score / penalty + received,
      missing: result.missing,
      conflicts: result.conflicts,
    });
  }
  return ranked;
}
