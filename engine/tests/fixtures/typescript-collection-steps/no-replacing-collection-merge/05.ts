export function f(parts: Map<string, number>[]) { const all = new Map<string, number>();
  for (const part of parts) for (const [key, value] of part) all.set(key, value); return all; }