export function f(xs: number[]) { for (const x of xs) { if (x > 3) continue; if (x > 1) return x; } return 0; }
