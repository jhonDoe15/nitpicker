declare function load(): void;
declare function pick(): number;
export function f(n: number, m: number) { if (n > m) return 1; if (m < n) return 2; if (n * 2 > m * 2) return 3; if (n + 1 > m + 1) return 4; return 0; }
