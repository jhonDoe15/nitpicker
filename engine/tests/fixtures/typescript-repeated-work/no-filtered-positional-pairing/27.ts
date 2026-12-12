export function f(a: number[], b: number[]) { const kept = b.filter((y) => y > 0); a.forEach((x, i) => use(x, kept[i])); }
declare function use(...xs: unknown[]): void;