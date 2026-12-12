export function f(list: number[], n: number) { let x = n; if (x > 0) return 0; for (x of list) { if (x > 0) return x; } return 1; }
