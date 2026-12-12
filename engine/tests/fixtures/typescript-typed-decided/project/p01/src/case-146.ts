declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n > 1) { if (-n < 0) return 1; if (n % 2 > 5) return 2; if (n / 2 > 0) return 3; if ((n | 0) > 0) return 4; if (~n < 0) return 5; } return 0; }
