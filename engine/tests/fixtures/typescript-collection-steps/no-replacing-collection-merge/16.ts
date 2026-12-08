export function f(parts: Map<string, Set<string>>[]) { const all = new Map<string, Set<string>>();
  for (const part of parts) for (const [key, values] of part) all.set(key, values); return all; }