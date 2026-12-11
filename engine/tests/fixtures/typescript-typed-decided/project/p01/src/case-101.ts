declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (Math.abs(n) < 0) return 1; if (Math.random() >= 1) return 2; if (Math.random() < 0) return 3; return 0; }
