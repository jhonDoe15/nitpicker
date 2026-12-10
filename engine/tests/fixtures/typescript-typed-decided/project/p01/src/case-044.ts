declare function assert(c: unknown): void; export function f(n: number) { assert(n > 0); return n <= 0 ? 1 : 2; }
