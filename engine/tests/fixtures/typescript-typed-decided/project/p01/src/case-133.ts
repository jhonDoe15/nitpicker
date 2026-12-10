declare function load(): void;
declare function pick(): number;
export function f(n: number | undefined) { if (n === undefined) return 0; if (n > 1) { if (n !== undefined) return 1; if (n > 0) return 2; } return 3; }
