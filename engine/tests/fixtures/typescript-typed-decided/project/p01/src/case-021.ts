let limit = 3; function under(n: number) { return n < limit; } export function f(n: number) { if (!under(n)) return 0; limit = 1; return under(n) ? 1 : 2; }
