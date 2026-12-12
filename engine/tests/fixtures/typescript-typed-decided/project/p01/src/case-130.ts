declare function load(): void;
declare function pick(): number;
export function f(n: number) { function inner() { if (n > 1) return 1; return 0; } if (n > 1) { return inner() > 0 ? 1 : n > 0; } return 0; }
