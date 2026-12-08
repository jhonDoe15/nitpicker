export function f(parts: Record<string, string[]>[]) { const all: Record<string, string[]> = {};
  for (const part of parts) Object.assign(all, { a: part.a }); return all; }