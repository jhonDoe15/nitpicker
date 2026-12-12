declare function load(): void;
declare function pick(): number;
export function f(n: number, cb: () => void) { if (n > 1) { cb(); if (n > 0) return 1; } return 0; }
