export function f(a: number[], b: number[], n: number) { for (let i = 0; i < n; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;