export function f(a: number[], b: number[]) { const kept = a.filter((x) => x > 0); for (let i = 0; i < kept.length; i++) { use(kept[i], b[i]); } }
declare function use(...xs: unknown[]): void;