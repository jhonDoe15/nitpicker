export function f(a: number[], b: number[]) { let i = 0; for (i = 0; i < a.length; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;