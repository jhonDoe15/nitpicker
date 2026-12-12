export function f(part: Map<string, Set<string>>) { const all = new Map<string, Set<string>>();
  for (const [key, values] of part) all.set(key, values); return all; }