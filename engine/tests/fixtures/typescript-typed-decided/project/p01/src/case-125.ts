declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n > 1) { if (n > 0 && n > -1) return 1; if (n > 0 || n > 5) return 2; if (n > 5 && n > 5) return 3; } return 0; }
