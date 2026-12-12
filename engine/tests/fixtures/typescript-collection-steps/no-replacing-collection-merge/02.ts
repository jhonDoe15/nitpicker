export function f(parts: Map<string, string[]>[]) { const all = new Map<string, string[]>();
  for (const part of parts) for (const [key, values] of part) { if (all.has(key)) continue; all.set(key, values); }
    return all; }