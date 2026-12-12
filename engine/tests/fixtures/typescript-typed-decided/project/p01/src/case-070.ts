export function f(xs: number[]) { let x = 0; for (const v of xs) { if (x === 0) { x = v; } } return x; }
