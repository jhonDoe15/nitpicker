const ok = (n: number) => n > 0; export function f(n: number) { if (ok(n)) return 1; return ok(n) ? 2 : 3; }
