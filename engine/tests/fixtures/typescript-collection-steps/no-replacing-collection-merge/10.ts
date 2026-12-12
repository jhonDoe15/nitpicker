export function f(parts: Set<string>[]) { const all: Set<string> = new Set();
  for (const part of parts) Object.assign(all, part); return all; }