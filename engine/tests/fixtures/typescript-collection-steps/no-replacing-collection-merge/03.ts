export function f(parts: Map<string, Set<string>>[]) { const all = new Map<string, Set<string>>();
  for (const part of parts) for (const [key, values] of part) { const kept = all.get(key);
    if (kept) for (const v of values) kept.add(v); else all.set(key, new Set(values)); } return all; }