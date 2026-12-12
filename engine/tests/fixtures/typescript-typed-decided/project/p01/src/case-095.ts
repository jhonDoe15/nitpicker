declare function load(): void; export function f(n: number) { if (n > 10) return 0; while (n > 20) { load(); } return n; }
