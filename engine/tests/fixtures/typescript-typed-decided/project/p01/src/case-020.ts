function ok(n: number) { return n > 0; } export function f(n: number, m: number) { if (!ok(n)) return 0; return m <= 0 ? 1 : 2; }
