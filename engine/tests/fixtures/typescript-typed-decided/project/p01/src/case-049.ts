function must(c: unknown): asserts c { if (!c) throw new Error("no"); } export function f(n: number) { must(n > 0); return n <= 0 ? 1 : 2; }
