import { cachedValue } from '../../values/caching/cached-value.mts';

export type Edge = {
  readonly source: string;
  readonly target: string;
  readonly kind?: string | undefined;
};
export type EdgeSide = 'source' | 'target';

export const SOURCE: EdgeSide = 'source';
export const TARGET: EdgeSide = 'target';

export type Fans = {
  readonly fanIn: (name: string) => number;
  readonly fanOut: (name: string) => number;
};

function neighbourCounts(
  edges: readonly Edge[],
  from: EdgeSide,
  to: EdgeSide,
): (name: string) => number {
  const neighbours = new Map<string, Set<string>>();
  for (const edge of edges) {
    cachedValue(neighbours, edge[from], () => new Set<string>()).add(edge[to]);
  }
  return (name) => neighbours.get(name)?.size ?? 0;
}

export function fansOf(edges: readonly Edge[]): Fans {
  return {
    fanIn: neighbourCounts(edges, TARGET, SOURCE),
    fanOut: neighbourCounts(edges, SOURCE, TARGET),
  };
}
