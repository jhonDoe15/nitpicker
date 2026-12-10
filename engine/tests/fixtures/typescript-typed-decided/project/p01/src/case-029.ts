function positive(n: number) { return n > 0; } function small(n: number) { return positive(n) && n < 10; } export function f(n: number) { if (!small(n)) return 0; return n < 0 ? 1 : 2; }
