export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) {
  const copy = [...(groups.get(x.k) ?? []), x]; use(copy); } }
declare function use(rows: Row[]): void;