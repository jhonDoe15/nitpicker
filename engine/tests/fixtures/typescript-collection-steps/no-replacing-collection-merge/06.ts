export function f(parts: Map<string, Set<string>>[]) { for (const part of parts) {
  const all = new Map<string, Set<string>>(); for (const [key, values] of part) all.set(key, values); use(all); } }
declare function use(x: unknown): void;