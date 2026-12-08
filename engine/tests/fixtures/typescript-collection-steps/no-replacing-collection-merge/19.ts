export function f(parts: Map<string, Set<string>>[], hooks: Record<string, () => void>) {
  const all = new Map<string, Set<string>>(); for (const part of parts) for (const [key, values] of part) {
    hooks[key](); all.set(key, values); } return all; }