declare function load(): void;
declare function pick(): number;
export function f(n: number, o: { x: number }) { if (o.x > 1) { load(); if (o.x > 0) return 1; } if (o.x > 1) { o.x = 0; if (o.x > 0) return 2; } if (n > 1 && (n = 0, true) && n > 0) return 3; return 0; }
