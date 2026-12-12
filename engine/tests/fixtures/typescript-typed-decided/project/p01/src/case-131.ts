declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n !== n) return 1; if (n === n) return 2; if (Number.isNaN(n)) { if (n > 0) return 3; } return 0; }
