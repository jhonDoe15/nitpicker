export function f(a: number[], b: number[]) { for (let i = 0; i <= a.length; i++) { use(a[i], b[i]); } }
declare function use(...xs: unknown[]): void;