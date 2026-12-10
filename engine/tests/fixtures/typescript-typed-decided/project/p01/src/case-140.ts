declare function load(): void;
declare function pick(): number;
export async function f(n: number, p: Promise<number>) { if (n > 1) { await p; if (n > 0) return 1; } return 0; }
export function* g(n: number) { if (n > 1) { yield 1; if (n > 0) return 2; } return 0; }
