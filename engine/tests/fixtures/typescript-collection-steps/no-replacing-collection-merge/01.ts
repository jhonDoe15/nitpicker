export function f(parts: Map<string, string[]>[]) { const all = new Map<string, string[]>();
  for (const part of parts) for (const [key, values] of part) { const e = all.get(key); if (e) e.push(...values);
    else all.set(key, values); } return all; }