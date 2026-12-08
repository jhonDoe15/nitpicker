export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(x.k, [...(groups.read(x.k) ?? []), x]); } }