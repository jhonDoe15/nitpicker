export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [x, ...(groups.get(x.k) ?? [])]); } }