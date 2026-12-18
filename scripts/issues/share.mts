import { effectiveSize, scoreOf } from './score.mts';

export const BLOCKER_SHARE = 0.5;
const ROUNDS = 200;
const SETTLED = 1e-12;

export type Node = {
  readonly number: number;
  readonly labels: readonly string[];
  readonly blockedBy: readonly number[];
};

export type Ranked = {
  readonly number: number;
  readonly own: number | undefined;
  readonly boost: number;
  readonly score: number | undefined;
  readonly missing: readonly string[];
  readonly conflicts: readonly string[];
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
  nodes: readonly Node[],
  blockers: ReadonlyMap<number, readonly number[]>,
  value: (number: number) => number,
  share: number,
): Map<number, number> {
  const next = new Map(nodes.map((node) => [node.number, 0]));
  for (const node of nodes) {
    const list = blockers.get(node.number) ?? [];
    for (const blocker of list) {
      next.set(blocker, (next.get(blocker) ?? 0) + (share * value(node.number)) / list.length);
    }
  }
  return next;
}

function boosts(
  nodes: readonly Node[],
  own: ReadonlyMap<number, number>,
  share: number,
): Map<number, number> {
  const blockers = openBlockersOf(nodes);
  let boost = new Map(nodes.map((node) => [node.number, 0]));
  for (let round = 0; round < ROUNDS; round += 1) {
    const current = boost;
    const next = shareRound(
      nodes,
      blockers,
      (number) => (own.get(number) ?? 0) + (current.get(number) ?? 0),
      share,
    );
    const change = Math.max(
      0,
      ...[...next].map(([number, value]) => Math.abs(value - (current.get(number) ?? 0))),
    );
    boost = next;
    if (change < SETTLED) break;
  }
  return boost;
}

export function rank(nodes: readonly Node[], share = BLOCKER_SHARE): Map<number, Ranked> {
  const scored = new Map(nodes.map((node) => [node.number, scoreOf(node.labels, 0)]));
  const own = new Map([...scored].map(([number, result]) => [number, result.score ?? 0]));
  const boost = boosts(nodes, own, share);
  const blockers = openBlockersOf(nodes);
  const ranked = new Map<number, Ranked>();
  for (const node of nodes) {
    const result = scored.get(node.number) as ReturnType<typeof scoreOf>;
    const received = boost.get(node.number) ?? 0;
    const penalty = effectiveSize(1, blockers.get(node.number)?.length ?? 0);
    ranked.set(node.number, {
      number: node.number,
      own: result.score,
      boost: received,
      score: result.score === undefined ? undefined : result.score / penalty + received,
      missing: result.missing,
      conflicts: result.conflicts,
    });
  }
  return ranked;
}
