export function f(xs: Row[], groups: Map<string, Row[]>) { let i = 0; while (i < xs.length) { const x = xs[i++]!;
  groups.set(x.k, [...(groups.get(x.k)! ?? []), x]); } }