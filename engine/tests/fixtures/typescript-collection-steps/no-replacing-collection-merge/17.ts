export function f(parts: Map<string, string[]>[]) { const all: Map<string, readonly string[]> = new Map();
  parts.forEach((part) => part.forEach((values, key) => all.set(key, values))); return all; }