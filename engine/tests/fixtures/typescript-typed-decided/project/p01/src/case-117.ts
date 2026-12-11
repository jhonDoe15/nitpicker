declare function load(): void;
declare function pick(): number;
export function f(n: number) { for (let i = 0; i < n; i++) { if (i < 0) return 1; if (i < n) return 2; } let j = 0; do { if (j > 5) return 3; j++; } while (j < 10); while (n > 3) { if (n > 2) return 4; n--; } return 0; }
