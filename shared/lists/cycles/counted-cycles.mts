import { addToGroup, appendAll, reachableFrom } from '../lists.mts';

type Edge<N> = { readonly source: N; readonly target: N };
export type HandedOn<C> = {
  readonly counter: C;
  readonly step: number;
  readonly isStopped: boolean;
};
type Followed<E, C> = { readonly edge: E; readonly handed: HandedOn<C> };
type Start<N, C> = { readonly node: N; readonly counter: C };

export function reachable<N>(start: N, edges: readonly Edge<N>[]): Set<N> {
  return reachableFrom([start], (current) =>
    edges.filter(({ source }) => source === current).map(({ target }) => target),
  );
}

function hasCycle<N>(edges: readonly Edge<N>[]): boolean {
  return edges.some(({ source, target }) => reachable(target, edges).has(source));
}

function cyclesOf<N, E extends Edge<N>>(edges: readonly E[]): E[][] {
  const cycles = new Map<N, E[]>();
  for (const edge of edges) {
    if (reachable(edge.target, edges).has(edge.source)) {
      const reached = reachable(edge.source, edges);
      const known = [...cycles.keys()].find(
        (member) => reached.has(member) && reachable(member, edges).has(edge.source),
      );
      const member = known ?? edge.source;
      addToGroup(cycles, member, edge);
    }
  }
  return [...cycles.values()];
}

export function withoutCycles<N, E extends Edge<N>>(
  edges: readonly E[],
  isLeftOut: (cycle: readonly E[]) => boolean,
): E[] {
  const leftOut = new Set(cyclesOf<N, E>(edges).filter(isLeftOut).flat());
  return edges.filter((edge) => !leftOut.has(edge));
}

function agrees<N, C>(counters: Map<N, C>, followed: readonly Followed<Edge<N>, C>[]): boolean {
  for (const { edge, handed } of followed) {
    if ((counters.get(edge.target) ?? handed.counter) !== handed.counter) {
      return false;
    }
    counters.set(edge.target, handed.counter);
  }
  return true;
}

export function reachesLimit<N, C, E extends Edge<N>>(
  cycle: readonly E[],
  start: Start<N, C>,
  handOn: (edge: E, counter: C) => HandedOn<C> | undefined,
): boolean {
  const counters = new Map([[start.node, start.counter]]);
  const leavingFrom = Map.groupBy(cycle, ({ source }) => source);
  const passed: Followed<E, C>[] = [];
  for (const [node, counter] of counters) {
    const leaving = leavingFrom.get(node) ?? [];
    const followed = leaving.flatMap((edge): Followed<E, C>[] => {
      const handed = handOn(edge, counter);
      return handed === undefined ? [] : [{ edge, handed }];
    });
    if (followed.length < leaving.length || !agrees(counters, followed)) {
      return false;
    }
    appendAll(passed, followed);
  }
  const standing = passed.filter(({ handed }) => handed.step === 0);
  const unguarded = passed.filter(({ handed }) => !handed.isStopped);
  return ![standing, unguarded].some((each) => hasCycle(each.map(({ edge }) => edge)));
}
