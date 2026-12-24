import { leavesOf, chain, dualOf, negation, skeletonKey } from './skeleton.mts';
import { appendAll } from '../../lists/lists.mts';
import type {
  Candidate,
  Chain,
  Deletion,
  Guard,
  Merge,
  Site,
  Skeleton,
} from '../typed/skeleton-types.mts';
import { required } from '../typed/term-parts.mts';

type Pair = [number, number];

const OPERAND = 'operand';

const MAX_POOL = 6;

function childrenOf(node: Skeleton): Skeleton[] {
  if (node.op === 'not') {
    return [node.kid];
  }
  return node.op === 'leaf' ? [] : node.kids;
}

function replaceChild(node: Skeleton, index: number, child: Skeleton): Skeleton {
  if (node.op !== 'and' && node.op !== 'or') {
    return negation(child);
  }
  const kids = node.kids.map((kid, at) => (at === index ? child : kid));
  return chain(node.op, kids);
}

function withReplaced(root: Skeleton, path: number[], replacement: Skeleton): Skeleton {
  const steps: { readonly node: Skeleton; readonly index: number }[] = [];
  let current = root;
  for (const index of path) {
    steps.push({ node: current, index });
    current = required(childrenOf(current)[index], OPERAND);
  }
  return steps
    .toReversed()
    .reduce((child, { node, index }) => replaceChild(node, index, child), replacement);
}

function chainSites(root: Skeleton): Site[] {
  const sites: Site[] = [];
  const pending: { node: Skeleton; path: number[] }[] = [{ node: root, path: [] }];
  for (const { node, path } of pending) {
    if (node.op === 'and' || node.op === 'or') {
      sites.push({ node, path });
    }
    for (const [index, kid] of childrenOf(node).entries()) {
      pending.push({ node: kid, path: [...path, index] });
    }
  }
  return sites;
}

function holdsAny(node: Skeleton, set: ReadonlySet<unknown>): boolean {
  return leavesOf(node).some((leaf) => set.has(leaf));
}

function deletions({ node, path }: Site, root: Skeleton, guard: Guard): Deletion[] {
  return node.kids.flatMap((kid, index) => {
    const twins = node.kids.filter((other) => skeletonKey(other) === skeletonKey(kid));
    if (holdsAny(kid, guard.pinned) || twins.length > 1) {
      return [];
    }
    const rest = node.kids.filter((_kid, at) => at !== index);
    return [
      {
        kind: 'delete' as const,
        index,
        site: { node, path },
        result: withReplaced(root, path, chain(node.op, rest)),
      },
    ];
  });
}

function atomsOf(kid: Skeleton, op: Chain['op']): Skeleton[] {
  return (kid.op === 'and' || kid.op === 'or') && kid.op === dualOf(op) ? kid.kids : [kid];
}

function subsets(pool: Skeleton[]): Skeleton[][] {
  const full = 2 ** pool.length - 1;
  return Array.from({ length: full - 1 }, (_unused, index) => index + 1).map((mask) =>
    pool.filter((_atom, at) => (mask >> at) % 2 === 1),
  );
}

function isSame(left: Skeleton[], right: Skeleton[]): boolean {
  return (
    left.length === right.length &&
    left.every((atom, index) => {
      const other = right[index];
      return other !== undefined && skeletonKey(atom) === skeletonKey(other);
    })
  );
}

function keptKids(node: Chain, [first, second]: Pair, kept: Skeleton[]): Skeleton[] {
  return node.kids.flatMap((kid, at) => {
    if (at === second) {
      return [];
    }
    return at === first ? [chain(dualOf(node.op), kept)] : [kid];
  });
}

function mergesOfPair(
  { node, path }: Site,
  { root, guard }: { readonly root: Skeleton; readonly guard: Guard },
  pair: Pair,
): Merge[] {
  const [first, second] = pair;
  const firstKid = required(node.kids[first], OPERAND);
  const secondKid = required(node.kids[second], OPERAND);
  const sides = [atomsOf(firstKid, node.op), atomsOf(secondKid, node.op)];
  const pool = sides.flat();
  const isFree = pool.every(
    (atom) => !(holdsAny(atom, guard.pinned) || holdsAny(atom, guard.throwers)),
  );
  if (!isFree || pool.length > MAX_POOL) {
    return [];
  }
  return subsets(pool)
    .filter((atoms) => !sides.some((side) => isSame(side, atoms)))
    .map((kept) => ({
      kind: 'merge' as const,
      first,
      second,
      site: { node, path },
      result: withReplaced(root, path, chain(node.op, keptKids(node, pair, kept))),
    }));
}

function pairMerges(site: Site, root: Skeleton, guard: Guard): Merge[] {
  const { kids } = site.node;
  return kids
    .flatMap((_kid, first) => kids.map((_other, second): Pair => [first, second]))
    .filter(([first, second]) => second > first)
    .flatMap((pair) => mergesOfPair(site, { root, guard }, pair));
}

function hasRepeatedKids(node: Skeleton): boolean {
  if (node.op === 'leaf' || node.op === 'not') {
    return false;
  }
  const keys = node.kids.map((kid) => skeletonKey(kid));
  return new Set(keys).size < keys.length;
}

function hasTwins(root: Skeleton): boolean {
  const pending: Skeleton[] = [root];
  for (const node of pending) {
    if (hasRepeatedKids(node)) {
      return true;
    }
    appendAll(pending, childrenOf(node));
  }
  return false;
}

export function candidatesOf(root: Skeleton, guard: Guard): Candidate[] {
  const all = chainSites(root).flatMap((site): (Deletion | Merge)[] => [
    ...deletions(site, root, guard),
    ...pairMerges(site, root, guard),
  ]);
  return all
    .filter((candidate) => !hasTwins(candidate.result))
    .map((candidate, order) => ({ ...candidate, order, size: leavesOf(candidate.result).length }))
    .toSorted((left, right) => left.size - right.size || left.order - right.order);
}
