export function f(xs: Row[], groups: Map<string, Row[]>) { for (const x of xs) { const group = groups.get(x.k);
  if (group) group.push(x); else groups.set(x.k, [x]); } }