declare function log(n: number): boolean; function ok(n: number) { return log(n) && n > 0; } export function f(n: number) { if (!ok(n)) return 0; return n <= 0 ? 1 : 2; }
