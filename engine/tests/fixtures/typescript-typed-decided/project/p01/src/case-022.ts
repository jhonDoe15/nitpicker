function deep(n: number): boolean { return n > 0 && deep(n - 1); } export function f(n: number) { if (!deep(n)) return 0; return n <= 0 ? 1 : 2; }
