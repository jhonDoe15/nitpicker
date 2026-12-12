export function f(parts: Record<string, string[]>[]) { const all = {};
  for (const part of parts) Object.assign(all, part); return all; }