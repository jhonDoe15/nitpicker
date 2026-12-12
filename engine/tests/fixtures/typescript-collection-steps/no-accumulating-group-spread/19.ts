export function f(xs: Row[], groups: Map<string, Row[]>) {
  xs.forEach((x) => groups.set(x.k, [...(groups.get(x.k) || []), ...x.items])); }