declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n > 1) { load(); if (n > 0) return 1; } else if (n > 2) { return 2; } else { if (n < 3) return 3; } return 0; }
