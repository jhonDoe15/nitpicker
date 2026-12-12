export function f(xs: Row[], a: Map<string, Row[]>, b: Map<string, Row[]>) { for (const x of xs) {
  a.set(x.k, [...(b.get(x.k) ?? []), x]); } }