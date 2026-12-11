declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n > 1) { if (n > 2) return 1; else return 2; } if (n > 1) return 3; if (n === 1 || n < 1) return 4; return 0; }
