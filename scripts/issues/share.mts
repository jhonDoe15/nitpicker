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
  readonly labels: readonly string[];
  readonly own: number | undefined;
  readonly boost: number;
};

type Cell = {
  readonly node: Node;
  readonly scored: Scored;
  readonly own: number;
  readonly blockers: Cell[];
  boost: number;
  next: number;
};

function cellsOf(nodes: readonly Node[]): Cell[] {
  const cells = nodes.map((node): Cell => {
    const scored = scoreOf(node.labels, 0);
    return { node, scored, own: scored.score ?? 0, blockers: [], boost: 0, next: 0 };
  });
  const byNumber = new Map(cells.map((cell) => [cell.node.number, cell]));
  for (const cell of cells) {
    for (const number of new Set(cell.node.blockedBy)) {
      const blocker = byNumber.get(number);
      if (blocker && blocker !== cell) {
        cell.blockers.push(blocker);
      }
    }
  }
  return cells;
}

function shareRound(cells: readonly Cell[], share: number): number {
  for (const cell of cells) {
    cell.next = 0;
  }
  for (const cell of cells) {
    const part = (share * (cell.own + cell.boost)) / Math.max(1, cell.blockers.length);
    for (const blocker of cell.blockers) {
      blocker.next += part;
    }
  }
  let change = 0;
  for (const cell of cells) {
    change = Math.max(change, Math.abs(cell.next - cell.boost));
    cell.boost = cell.next;
  }
  return change;
}

export function rank(nodes: readonly Node[], share = BLOCKER_SHARE): Map<number, Ranked> {
  const cells = cellsOf(nodes);
  Array.from({ length: ROUNDS }).some(() => shareRound(cells, share) < SETTLED);
  return new Map(
    cells.map((cell) => {
      const { score, missing, conflicts } = cell.scored;
      const penalty = effectiveSize(1, cell.blockers.length);
      const ranked: Ranked = {
        number: cell.node.number,
        labels: cell.node.labels,
        own: score,
        boost: cell.boost,
        score: score === undefined ? undefined : score / penalty + cell.boost,
        missing,
        conflicts,
      };
      return [cell.node.number, ranked];
    }),
  );
}
