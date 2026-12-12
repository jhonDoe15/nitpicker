declare const console: { assert(c: unknown): void }; export function f(n: number) { console.assert(n > 0); return n <= 0 ? 1 : 2; }
