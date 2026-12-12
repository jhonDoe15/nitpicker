export function f(xs: Row[], groups: Map<string, Row[]>, defaults: Row[]) { for (const x of xs) {
  groups.set(x.k, [...defaults, x]); } }