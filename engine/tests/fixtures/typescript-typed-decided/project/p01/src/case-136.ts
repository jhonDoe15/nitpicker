declare function load(): void;
declare function pick(): number;
export function f(a: { b: { c: number } }) { if (a.b.c > 1) { if (a.b.c > 0) return 1; a.b = { c: 0 }; if (a.b.c > 0) return 2; } return 0; }
