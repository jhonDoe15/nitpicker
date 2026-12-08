export function f(xs: Row[], groups: Map<string, Row[]>, cache: Row[]) { for (const x of xs) {
  groups.set(x.k, [...(cache ?? []), x]); } }