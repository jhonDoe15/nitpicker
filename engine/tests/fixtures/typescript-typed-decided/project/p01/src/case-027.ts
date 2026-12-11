function ok(n: number) { return n > 0; } export function f(n: number) { if (!ok(n)) return 0; return n <= 0 ? 1 : 2; }
