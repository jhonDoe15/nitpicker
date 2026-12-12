declare function load(): void; export function f(n: number) { let i = n; while (i > 0) { i -= 1; if (i > 0) { load(); } } return i; }
