export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  groups.set(key(x), [...(groups.get(key(x)) ?? []), x]); } }