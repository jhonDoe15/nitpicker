declare function load(): void;
declare function pick(): number;
export function f(n: number) { if (n > 1) { n++; if (n > 0) return 1; } if (n > 2) { delete (globalThis as any).x; if (n > 1) return 2; } return 0; }
